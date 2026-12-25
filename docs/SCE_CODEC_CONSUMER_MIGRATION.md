# Codec API changes a downstream consumer makes

A consumer that pins SCE at a commit and regenerates its codecs reads this file when it moves the pin. Each section
is one landing, oldest first, and names:

- the commit that changed the generated or runtime API;
- what stops compiling or behaves differently in the consumer's code;
- how to write it now.

The design behind each change is in the ADR it names; this file only says what the consumer does. ADR 0078 makes
it a rule: a landing that changes what a consumer compiles against, or what a decode accepts, adds its section here
in the same commit. A consumer moving
across several landings moves its pin one section at a time, regenerating and building at each. Each step's errors
then come from one change and point at one replacement, where a single move across all of them mixes every change
into one set of errors.

Before regenerating at a new pin, check every codec document the consumer owns, and write the generated tree only
once every document passes, so that a refused generation never leaves a tree that is half one pin and half the
other. From Rust, `sce_build::check_forge_files(&paths, language, &include_dirs, &options)` answers every document's
verdict in one call, in order, writing nothing (ADR 0078 §3). From a shell,
`sce-codegen --error-format=json check <document> -l <language>` answers one document the same way.

## A codec states whether its encode can refuse: `sce:encode-may-fail` (ADR 0065 step 1)

Landing: `b1ede72108`.

- A codec whose encode can refuse a value declares `sce:encode-may-fail="true"` on its root; the build refuses a
  missing declaration (`codec/undeclared-encode-refusal`) and an untrue one
  (`codec/encode-may-fail-without-refusal`).
- A total codec's `encode_to_vec` returns `Vec<u8>` and its `encode` only the sink's error. A `may-fail` codec's
  return `Result<_, CodecError>`.
- An implementor of `SceSink` outside the tree adds `type Error = CodecError;`.
- Each later landing that removes a kind of refusal makes some declarations untrue. After moving the pin, drop the
  declaration from each document the build names with `codec/encode-may-fail-without-refusal`, and remove the `?` or
  `.expect(..)` at that codec's `encode_to_vec` call sites. Whether a held codec can refuse is computed from its own
  document, not read from its declaration, so dropping a child's declaration never makes its parent's untrue: one
  pass over the refused documents is enough.

## The default arm's tag is a type (ADR 0065 §6 R3)

Landing: `11e90bcd77` (with `ed2f5d7453`).

- A variant's catch-all arm holds `{Codec}UnknownTag`, built with `{Codec}UnknownTag::new(tag) -> Option<Self>`; the
  `Option` is `None` for a tag a known arm names.
- To move one codec's unknown tag into another's whose arms name the same tags under the same bits, use
  `UnknownTag::from_unknown` (`use sce_forge_runtime::codec::UnknownTag;`). The inclusion is checked when the call
  compiles, so there is no `unreachable!()` for a `None`.

## A list is held within its bound as a type (ADR 0065 §6 R2)

Landing: `9584ab3731`, trees `a1046ed4da`.

- A codec no longer refuses a list on encode, and 14 SCE documents became total: see the first section for
  declarations.
- The source trait's list accessor returns `BoundedIter<I, MAX>`. A hand-written source builds it with
  `BoundedIter::new(iter)` (checked, `None` past the bound), from a held `Bounded` with `.iter()`, or keeps the count
  of one it has with `.map(..)` (`self.list.iter().map(Entry)`). Since ADR 0204's amendment of 2026-12-09, `I` is an
  `ExactSizeIterator` whose length is the count: `new` takes one, and an iterator that does not count its own
  entries is taken by `BoundedIter::counting(iter)`, which counts it once and stops the program where its walk then
  disagrees.
- `{Codec}Parts`, the owned form and the view hold a list as `Bounded<L, MAX>`. Build it with `Bounded::new(list)`
  (checked), `From<&[T; N]>` for an array within the bound, or `From<heapless::Vec<T, N>>` with `N <= MAX` (both
  checked when compiled). Read it through `Deref`, `.iter()`, `.len()`, `.inner()`, `.into_inner()`; an owned list
  of the storage profile reads through `.list_iter()`. A `Bounded` has no mutable access.
- The decoded eager struct keeps its `heapless::Vec<_, MAX>`.
- An owned TLV chain's capacity is its `max-depth` (it was 16).
- A type that held a list of an owned form directly (`SceList` bounds on a consumer's own wrapper) holds the
  `Bounded` instead.

## A flag input the value says is no encode argument (ADR 0065 §6 R4a)

Landing: `a17721f5cb`.

- An input that one gated field or one embedded body says is derived from the value. `encode` no longer takes an
  argument for it, and `{Codec}::input_{i}(src)` returns it; `decode` still takes it.
- A parent's carrier flag bound to such a child is derived from the child, so the parent no longer passes the bit,
  and a flag that could be overridden lost its override where it became derived.
- A Rust broadcast log of an element that says a flag input stores it as the element says it; `publish` no longer
  takes it.

## A variant's tag is read from the arm a value holds

Landings: `e5f4a7fcf8`, `90f2a4807a`.

- `{Codec}VariantSource::tag()` and `{Codec}::tag_of(src)` are new.
- A Rust broadcast log's `publish` drops its tag parameter, and its `Item` drops its `tag` field; read it with
  `Element::tag_of(&item.element)`.
- `81fbddad13` adds `reader_deferred` to the Rust log; nothing existing changes.

## The fields one gate decides are one group (ADR 0065 §6 R4b)

Landing: `7d003ca72a`, trees `5a1145e4d0`.

- Two or more presented fields gated on one one-bit flag or flag input stop being separate `Option` fields. Each
  form (source trait, parts, decoded value, view, owned) holds one field named after the gate:
  - one side: `Option<{Codec}{Gate}<..>>`, a struct of the fields present while the gate holds (or while it does
    not, for `!Gate`);
  - both sides: an enum `{Codec}{Gate}` with `{Gate}(..)` and `Not{Gate}(..)`.
- A length stated while its content is absent belongs to the side where the content is absent.
- Code that read or set the members one by one reads them through the group and builds the group whole: a codec
  whose `sn_res` and `batch_size` are gated on `S` holds `s: Option<{Codec}S>`, read as
  `v.s.map(|g| g.sn_res)`. The gate flag is derived from the group and is no longer set by hand.

## A disjunction of a codec's own flags is a group of arms (ADR 0065 §6 R4c)

Landings: `4cfff49760`, `5779e8ecc1`.

- A gate `a.X || b.Y` over one-bit flags of the codec's own carrier makes a group with one arm for each assignment
  that satisfies it, named after the flags it holds set (`WantsA`, `WantsB`, `WantsAWantsB`). The group is an enum
  `{Codec}{Carrier}{Flags}` in Pascal case word by word (`CodecPresentIfDisjunctionFlagsWantsAOrWantsB`), held as
  `Option<..>` in a field named after the carrier and its flags (`flags_wants_a_or_wants_b`), `None` where no flag
  is set. A flag written in capitals is a word (`Current`, not `CURRENT`).
- The flags are derived from the arm.

## An entry-flag chain holds at least one entry (ADR 0065 §6 R7)

Landing: `b43122a815`.

- A decode refuses, as `NeedMoreBytes`, a frame that ends before the first entry of a chain closed by an entry flag.
  A consumer that read such a frame as an empty chain receives the refusal.

## An entry-flag chain is a list of one entry or more (ADR 0065 §6 R7)

Landing: `e89183dd53`, trees `fb93729dea`.

- `Bounded` and `BoundedIter` take a third parameter, the fewest entries: `Bounded<L, MAX, MIN = 0>`. A chain closed
  by an entry flag (`terminate-on="entry-flag"`) is `Bounded<_, MAX, 1>` in every form, the decoded value included,
  which held a bare `heapless::Vec<_, MAX>` before. A value with no entry cannot be built: `Bounded::new` answers
  `None` for an empty list, and the default value holds one default entry.
- Code that pushed into a decoded value's chain fills it through `refill(|v| { .. })`, which checks the count it
  leaves against both bounds. Code that read it reads through `Deref` as before.
- An always-present chain's view holds its first entry apart from the rest (`NonEmptyListView`).

## A declared bound is part of a field's type (ADR 0077 step 1)

Landing: `3ee3508e44`, trees `dbd58e4ad8`, `15f1340899`.

- Every backend's decode refuses a `tail` or `length-ref` field longer than its bound, and a list whose count is
  past its `max-count`, before it slices or allocates: `LengthOutOfRange` for a byte or text length,
  `TooManyElements` for a count. A frame past its bound is never reported as `NeedMoreBytes`.
- C++ and Kotlin return their sentinel and record the reason on the cursor (`SceCursor::last_refusal()`,
  `SceCursor.lastRefusal`). Python's `decode` returns `None` for every refusal, on the positional path too, where an
  undeclared enum value used to raise. C11 returns `SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE` or the new
  `SCE_FORGE_CODEC_TOO_MANY_ELEMENTS`, and a C11 encode refuses a list or chain past its bound with the status its
  decode gives.
- The parser requires `sce:max-size` on every `tail` and `length-ref` field and `max-count` on every
  `<sce:repeat>` (`validation/missing-attribute`).
- No declaration changes. A test that expected an over-bound frame to decode, or to be refused as `NeedMoreBytes`,
  expects the new refusal.

## Lists refined by the kind of entry a chain's gate names (ADR 0065 §6 R6, runtime)

Landing: `c56b2aae14`.

- The runtime adds `Key`, `Except`, `Placed`, `Slot` and `Slots` (module `membership`, re-exported from `codec`).
  No generated codec uses them yet and nothing a consumer wrote changes. They are the types a codec gated on
  `chain.has(k)` will hold once R6a lands: the chain without the named entry where the gate does not hold, and the
  other entries with the named entry's place where it does.

## The refined chains take the chain's bounds (ADR 0065 §6 R6, runtime)

Landing: the commit that adds this section.

- `Except<L, K>` is `Except<L, K, MAX, MIN = 0>`: it counts the chain against its bounds, as `Bounded` does, so it
  holds the bare list. `Placed<L, K, MAX>`'s `MAX` is the chain's bound, the named entry included, where it was the
  bound of the others. Neither type had a user outside the runtime.
- The runtime adds `place_first` (a decoded chain placed at its first entry of the kind), `Without` and `SkipAt` (a
  list read without one entry, which a view holds), and `Except::slots`, so either arm is walked as `Slots`.

## A gate on a chain's bare entry is a group of the chain (ADR 0065 §6 R6a)

Landing: the commit that adds this section.

- A field gated on `chain.has(k)`, where the entry of kind `k` is its identifier alone (the identifier is the
  entry's whole flags carrier less the chain's own flag, and the variant arm it selects presents nothing), is
  held with the chain in one group: `{Codec}{Chain}Has0x{k}`, accessor `{chain}_has_0x{k}`, arms `Has0x{k}` and
  `NotHas0x{k}`. The chain and the gated fields are no longer fields of their own.
- In `Has0x{k}` the chain is `Placed<L, {Codec}{Chain}Has0x{k}Key, MAX>`: the other entries and the place of the
  named entry among them. Build it with `Placed::new(others, place)` (or `Placed::from_list` for a storage
  profile's list); the encode writes the named entry at the place. In `NotHas0x{k}` it is
  `Option<Except<L, Key, MAX, MIN>>` (no `Option` for an ungated chain), built with `Except::new(list)`.
- A decode reads the chain whole and places it at its first entry of the kind, so a frame is written back with
  its entries where they came.
- A document whose only refusal was this gate drops `sce:encode-may-fail`; the conformance `chain_has_marker`
  did. A consumer's `put` that gates its payload on the shared-memory marker follows the same shape.

## A gate on a gated chain's entry with content is a group of the chain (ADR 0065 §6 R6b-1)

Landing: the commit that adds this section.

- A field gated on `chain.has(k)`, where the chain is itself gated and the entry of kind `k` carries more than its
  identifier, is held with the chain in one group of the same names as R6a's (`{Chain}Has0x{k}`). Where the gate
  holds, the chain is `Having<L, {...}Key, MAX>`: the chain whole, holding an entry of the kind where it stands.
  Build it with `Having::new(list)` (or `Having::from_list`). Where it does not, the chain is
  `Option<Except<L, Key, MAX, MIN>>`, as in R6a.
- The runtime adds `Having`, and `GateVar::Member` carries whether the entry is bare.
- A document whose only refusal was this gate drops `sce:encode-may-fail`; the conformance `chain_has_envelope`
  did. A gate of a key its identifier cannot hold stays refused where the import is resolved.

## A bounded bytes or text field is held within its bound as a type (ADR 0077 step 2)

Landing: the commit that adds this section.

- In Rust, a `tail` or `length-ref` field of type `bytes` or `string` is held as `Bytes<'a, MAX>` or
  `Text<'a, MAX>` (`Bytes<'a, MAX, 1>` under `sce:length-arith="+1"`), where it was `&'a [u8]` or `&'a str`: the
  decoded struct, the view, `{Codec}Parts` and the source trait's accessor (`Bytes<'_, MAX>`). `MAX` is the
  declared `sce:max-size` cut to what the length field carries. Both are names for `Bounded<&[u8], MAX, MIN>` and
  `Bounded<&str, MAX, MIN>`, the list type of R2.
- Build one with `Bounded::new(slice)` (checked, `None` outside the bounds) or, for bytes, `(&array).into()` (an
  array whose length lies in the bounds, checked when compiled). Read it through `Deref`, `.len()`,
  `.into_inner()` (the slice or `str`), or compare it with a slice, an array or a `str` directly
  (`decoded.payload == b"abc"`). An `Option` of one compares after `.map(|v| v.into_inner())`.
- The owned form holds the profile's container inside a `Bounded`: `Bounded<S::Bytes<N>, MAX>` where it was
  `S::Bytes<N>`, and `Bounded<S::Str<N>, MAX>` for text. Build it by hand with `Bounded::from_slice(bytes)?` or
  `Bounded::from_text(text)?` (`LengthOutOfRange` outside the bounds), where it was `SceBytes::from_slice` or
  `SceString::from_text`; read it with `.as_bytes()` or `.as_text()`. An `OriginStorage` profile's container is
  checked once after the profile builds it.
- A codec whose only refusals were a length its field could not carry, or a `+1` length that could not be
  negative, is now total: its `encode_to_vec` returns `Vec<u8>` and `measure` its `Measured`, and its
  `sce:encode-may-fail` is untrue and refused. 30 SCE documents dropped it, among them the Zenoh `hello`,
  `init_body`, `join`, `scout`, `source_info`, the extension `attachment`, `encoding_info` and `timestamp`, and
  the `tlv_entry` and `keyexpr_entry` elements. Run the check of the introduction over every document and drop
  each declaration it reports as untrue; a parent that held only such codecs drops its own.
- A test that offered an over-bound value to an encode and expected the refusal makes the value instead and
  expects `None` (or `LengthOutOfRange` from `from_slice`): the value has no frame, so it cannot be made.
- C++, Go, Kotlin and Python encode a value whose byte string, text, list or chain is outside its bound by
  refusing it before the first byte, with the error a decode of that frame gives: `LengthOutOfRange` or
  `TooManyElements`. They wrote such a value before, and a frame no decoder accepts came out. The convenience
  facade of every codec with such a field is fallible: C++ `encode_to_vec` returns
  `std::optional<std::vector<std::uint8_t>>`, Go `EncodeToBytes` returns `([]byte, error)` and Kotlin
  `encodeToByteArray` returns `ByteArray?`. Python's `encode` raises the error. A broadcast log's `publish`
  refuses such an element with it, where it was `BufferOverflow`.

## The gates on a chain's entries are one group, and `Chain` holds its chain (ADR 0065 §6 R6b-2)

Landing: the commit that adds this section.

- The runtime's `Except<L, K, MAX, MIN>` and `Having<L, K, MAX>` are gone. `Chain<L, H, A, MAX, MIN>` replaces both:
  `H` and `A` are tuples of kinds, the chain holds an entry of each kind of `H` and of none of `A`.
  - `Except<L, K, MAX, MIN>` is `Chain<L, (), (K,), MAX, MIN>`.
  - `Having<L, K, MAX>` is `Chain<L, (K,), (), MAX, MIN>`, with the chain's fewest entries stated.
  - `Chain::new`, `from_list`, `iter`, `list_iter`, `inner`, `into_inner`, `len` and `is_empty` do what the two types'
    methods did, and `new` still answers `None` for a chain that is not one. `Placed` is unchanged.
- A chain that is always present now holds its memberships as a group too, whatever its entries hold, as a gated
  chain's do. The chain and every field its gates reach are no longer fields of their own. A chain a gate reads with
  no group before this landing changes shape here; a `sce:encode-may-fail` that was there for this gate alone is now
  refused and is dropped.
- Every gate on one chain's entries is in one group, with each one-bit flag of the codec's own carriers a gate joins
  with one (`chain.has(7) || header.wide`). It has an arm for every assignment of them.
  - The group is `{Codec}{Chain}Has0x{a}Has0x{b}{Carrier}{Flag}`, accessor `{chain}_has_0x{a}_has_0x{b}_{carrier}_{flag}`:
    the kinds, then the flags. A group of one kind keeps the name R6a gave it.
  - An arm is named by what it sets, `Has0x{a}Wide`, and `Neither` is the arm that sets nothing. One gate keeps
    `Has0x{k}` and `NotHas0x{k}`.
  - Each kind has its own type, `{Codec}{Chain}Has0x{k}Key`, the name a group of that kind alone gave it.
  - The flag leaves the value: the encode writes it from the arm, and the carrier's other bits stay the value's.
- A value's default is the chain's own default in the arm its entries' kinds select with every flag clear, and each
  field at its type's default. The bare entry's chain of R6a, the one gate on an entry that is its identifier alone,
  keeps `Placed` and its default, the named entry alone. A bare entry among other gates is held where it stands, in
  `Chain`, like any entry.
- The gates stay checks, and `sce:encode-may-fail` stays right, where a gate reads two chains' entries, an input, or a
  flag something else derives, or where one chain's atoms number more than eight, which is 256 arms.
- A chain's identifier is judged before the codec's `sce:encode-may-fail`, so a document whose identifier names
  nothing of its entry codec is told that first.

## A CBOR codec's strings and byte strings are held within their bounds (ADR 0065 §6 R1)

Landing: the commit that adds this section.

- In Rust, a CBOR map entry with `sce:max-size` is held as `Text<'a, MAX>` or `Bytes<'a, MAX>`, and an exact-length
  one as `Bytes<'a, N, N>`, where they were `&'a str` and `&'a [u8]`. Build and read them as in the section on ADR
  0077 step 2. The owned form holds `Bounded<S::Str<N>, MAX>`, `Bounded<S::Bytes<N>, MAX>` and
  `Bounded<S::Bytes<N>, N, N>`. An entry with no size keeps its bare type.
- An exact-length value converts to its array, `.into()` to `&[u8; N]` or `[u8; N]`, because its length is proved.
- A CBOR map whose only refusals were these sizes is now total: its `encode_to_vec` returns `Vec<u8>`, and its
  `sce:encode-may-fail` is untrue and refused. Three SCE documents dropped it, among them
  `stdlib/mesh/envelope.scxml`. A map with an enum on a signed carrier keeps it.
- The Rust mesh crate follows. Its `Envelope` takes these types, and `Router::send` and `Router::invoke` answer
  `RouterError::Encode(CodecError::CborOutOfRange)` where they build the envelope, not where they encode it. Read
  the payload of a decoded envelope with `envelope.data.into_inner()`.
- `Bounded`'s `Default` is one impl over the new `Fewest` trait, which every list a bound holds implements. A
  `Bounded<&[T], MAX>` of anything but bytes has no default.
- The other backends do not change: their CBOR templates refuse these sizes as they did.

## Two lists of one count are one value (ADR 0065 §6 R5)

Landing: the commit that adds this section.

- A list always present and a list one flag gates, sharing one count, are held with the flag in one group, named
  as any gate's group (`{Codec}{Carrier}{Flag}`, accessor `{carrier}_{flag}`, arms `{Flag}` and `Not{Flag}`). The two
  lists are no longer fields of their own.
- Where the gate holds, the arm holds `Aligned<A, B>` under the two lists' names joined (`links_weights`). Build it
  with `Aligned::new(first, second)`, which answers `None` for two lists of different counts, and read it with
  `first()`, `second()` and `into_parts()`. Where it does not, the arm holds the first list alone.
- `Aligned` takes each form's own lists: a `heapless::Vec`, a `Bounded` slice for the parts, a view's list, or a
  `BoundedIter` for a hand-written source. The encode no longer compares the two, so it no longer refuses with
  `InconsistentSource`, and a document whose only refusal was this drops `sce:encode-may-fail`; the conformance
  `repeat_unconditional_count` did.
- Three lists of one count, two lists that are both gated, and two that are always present stay a check, and the
  declaration stays right for them.

## A flag input every arm of a variant says is said by the value (ADR 0065 §6 R4d)

Landing: the commit that adds this section.

- In Rust, a codec whose `<sce:variant>` hands a flag input to every arm, the default among them, where each arm's
  codec says that input, now says it too. Its `encode`, `measure` and `encode_source` no longer take the input, and
  `{Codec}::input_{i}(src)` returns the one the arm says. `decode` still takes it, since the parent reads the bit
  first.
- A codec that holds it follows R4a: a carrier flag bound to the input is derived from the body, so a value's copy of
  that bit is ignored on the wire, and a codec that hands the input on says it too. Drop the argument at each call.
- A codec whose only refusal was that a held arm could say the input otherwise is now total: its `encode_to_vec`
  returns `Vec<u8>`, and its `sce:encode-may-fail` is untrue and refused. Run the check of the introduction over every
  document and drop each declaration it reports as untrue; a parent that held only such codecs drops its own.
- The other backends do not change: their encode is still handed every input.

## A flag input some arms of a variant read is said by those arms (ADR 0065 §6 R4e)

Landing: the commit that adds this section.

- In Rust, a codec whose `<sce:variant>` hands a flag input to some arms only now says it too. Its `encode`, `measure`
  and `encode_source` no longer take the input, and `{Codec}::input_{i}(src)` returns `Option<bool>`: the arm's input,
  or `None` for a value in an arm that does not read it. `decode` still takes it.
- A codec that hands such an input on to a body, always there, says it the same way.
- A codec whose only refusal was that bind is now total, and its `sce:encode-may-fail` is untrue and refused. Run the
  check of the introduction and drop what it reports. The extension entries with one ZBuf arm are the case in the
  tree; the chain that holds one keeps its declaration.
- A carrier flag bound to such a body stays the value's: it is checked against the body where the body says the input,
  and a disagreement is `PresentIfMismatch`. A broadcast log's `publish` still takes such an input.
- A broadcast log over an element that says an input in some of its values only takes it in `{Log}GivenFlags`
  (`publish(&mut publisher, &element, given)`): it stores what the value says where it says it
  (`{Codec}Wire::input_{i}` answers `Some`) and the given bit where it says nothing, and hands the encode no such
  input. The item a read returns still holds every flag in `{Log}Flags`. The fix was landed after this section; the
  logs before it did not compile.
- The other backends do not change.

## A list whose entries say the flag it hands them holds it as its start (ADR 0065 §6 R8a)

Landing: the commit that adds this section.

- In Rust, a list or a chain whose entries say a flag input that the parent binds to one of its own flags, or hands on
  from its own input, is held as `Lawful<list, law>`: the list together with its start, the value it hands every
  entry. Each form holds it that way: the value, `Parts`, the view and the walk the source trait returns. The codec
  names the law `{Codec}{List}Law` and the value's list at a profile `{Codec}{List}List<S>`.
- Make one with `Lawful::new(start, list)`, which returns `None` where an entry says the input otherwise than `start`.
  Read the start with `.start()`. Everything the list did before is reached through it as before (`len`, `iter`,
  `inner`). A source of your own returns `list.walk()` (`list_walk()` on a profile's list), which keeps the start and
  holds each entry to the law as it is walked; a walk whose entries say otherwise panics, as a walk whose count
  changes does.
- The parent's flag is written from the start, whatever the carrier the value presents holds in its bit. An empty list
  still has a start. While a gated list is absent, the carrier keeps the bit the value presents.
- A codec that hands its own input on to such a list says the input by the start. Its `encode`, `measure` and
  `encode_source` no longer take the input, and `{Codec}::input_{i}(src)` returns it, as `Option<bool>` where the list
  is gated. `decode` still takes it.
- A parent no longer sets that flag of the codec in place of the value's, so the codec has no `{Codec}Overrides` field
  for it.
- A codec whose only refusal was that bind is now total, and its `sce:encode-may-fail` is untrue and refused. Run the
  check of the introduction and drop what it reports. A list whose entries also take an input from the entry before
  keeps its declaration until R8b.
- The other backends do not change.

## A chain holds the input it supplies from the entry before as its law (ADR 0065 §6 R8b)

Landing: the commit that adds this section.

- In Rust, a chain that supplies an input to each entry from the entry before (`<sce:entry-flag-bind
  previous-entry-id>`), where the entry says the input, is held as `Lawful<list, law>` as R8a's lists are. Its law's
  start is `()`: nothing for a value to give. A chain that also hands every entry a bound flag starts from
  `(flag, ())`.
- `Lawful::new(start, list)` returns `None` where an entry says the input otherwise than the entry before asks of it:
  set after an entry with the identifier, clear after any other and for the first.
- An entry that says the input in some of its values only (an extension entry whose ZBuf arm alone reads it) says
  nothing from the others, and that disagrees with no state. The same holds now for a list's bound flag, so such a
  list is held to its law too rather than checked.
- `Says::says` returns `Option<bool>`. A source of your own that implements it returns `None` for an entry that says
  nothing of the input.
- The codec names the kind the chain waits for `{Codec}{Chain}…Key`, as a gate's kind is named.
- A codec whose only refusal was that bind is now total, and its `sce:encode-may-fail` is untrue and refused. Run the
  check of the introduction and drop what it reports. In the tree that is the query value and the four chains that
  read the entry before; in the consumer, the query and the request.
- The other backends do not change.

## A deployment says what its storing forms hold (ADR 0077 §7)

Landing: the commit that adds this section.

- A field's `sce:max-size`, `max-count` and `max-depth` are its bound: what the protocol lets a frame say, the same on
  every profile. What a node stores is the deployment's, and the deploy input states it:

  ```yaml
  codecs:
    msg_put:
      capacity:
        payload: 256
        slices: 4
  ```

- `sce-codegen generate --deploy <file>` and `check --deploy <file>` read it, and from Rust
  `ForgeCompileOptions::codec_capacities` takes it. A deployment of codecs alone needs no `topology:`.
- With no capacity stated a field stores its bound, so nothing changes for a document or a build that states none.
- A capacity sizes what stores: an inline owned buffer or list, a list decoded eagerly, a C11 array. A borrowed
  decode and a view hold the receive buffer's bytes and read up to the bound.
- Past its capacity a storing form refuses with `CodecError::CapacityExceeded` in Rust and
  `SCE_FORGE_CODEC_CAPACITY_EXCEEDED` in C11: this node cannot hold the field. Past the bound a frame stays
  `LengthOutOfRange` or `TooManyElements`. The other backends' containers grow, so they have no such refusal.
- A Rust decode that stops past a capacity judges the frame whole before it answers: a malformed frame gets its own
  error, and `CapacityExceeded` means the frame parses. It reads the frame a second time, as its view, only on that
  path, so a deployment that states a capacity generates the views too. C11 has no view yet: it stops at the field, so
  there `SCE_FORGE_CODEC_CAPACITY_EXCEEDED` says the frame was well formed up to that field and nothing about the
  rest.
- This renames an error a consumer may match. Where a fixed list or buffer was full, Rust said `TooManyElements`: a
  list decoded eagerly, `try_into_owned_in::<Inline>`, the owned projections and `SceList::try_push`, `SceStr::from_view`
  and `SceByteBuf::from_slice`. Each now says `CapacityExceeded`. With no capacity stated these are reached only by an
  owned value past its list's size, since the bound refuses first.
- A capacity is refused (`codec/capacity-invalid`) where it names no field of the codec, a field of no variable
  length, nothing at all, or more than the field's bound.
- A capacity naming a codec no document is, a misspelled name, is refused by `check_forge_files`, which sees the whole
  set, under the path `deploy`. A single compile sees one document and its imports and cannot tell.
- The bound itself stays required until the next landing, which lets a field state none.

## A list's decode reserves what its frame backs (ADR 0077 §7)

Landing: the commit that adds this section.

- C++ and Go list decodes reserve `cursor.entries_backed(count)` and `cursor.EntriesBacked(uint64(count))`, where they
  reserved `count`. A generated codec now needs the runtime of this commit, so move the two together.
- A frame decodes as it did. A list that is longer than the bytes that remain cannot exist, since an entry takes a byte
  at least, so only a frame that was going to fail reserves less, and a list grows past a short reservation as it did.
- Nothing else changes for a document: every list still has its `max-count`. This is what lets a later landing admit a
  list with none.

## A chain states no overflow policy, and past its depth it is a list past its count (ADR 0077 §7)

Landing: the commit that adds this section.

- `<sce:tlv-chain>` no longer takes `on-overflow`. The grammar refuses a document that states it, whatever the value, so
  delete the attribute. What a node does past what it holds is the node's, and it refuses.
- `truncate` is gone, and so is `codec/tlv-chain-truncate-under-entry-flag`. It dropped entries silently, so a re-encode
  differed from its frame. No shipped document used it. A document that did now refuses such a frame.
- `CodecError::TlvChainOverflow` is gone, with `SCE_FORGE_CODEC_TLV_CHAIN_OVERFLOW`, Go's `ErrTlvChainOverflow` and
  Python's `TlvChainOverflow`. A chain past a stated `max-depth` is `TooManyElements`, as a list past its `max-count` is:
  the frame is malformed. Replace a match on the old name with `TooManyElements`. C11's status 3 stays unassigned.
- A chain past a deployment's capacity stays `CapacityExceeded`. If the depth a document states is what your node holds
  and not what the protocol says, it is calling a valid frame malformed: state the capacity in the deployment instead.
  The next landing lets the document drop `max-depth`.
- C++ and Kotlin record a chain past its depth on the cursor, where they returned the bare sentinel, so `last_refusal`
  reads `TooManyElements`. An encode's refusal was already that on both.
- A conformance reject vector that named `tlv-chain-overflow` names `too-many-elements`. The pseudocode line reads
  `tlv-chain max-depth <n> terminate <s>`.

## A storage profile answers field by field (ADR 0077 §7)

Landing: the commit that adds this section.

- `CodecStorage` is gone. A profile implements `HoldsList<Tag>`, `HoldsStr<Tag>` and `HoldsBytes<Tag>`, and each variable
  field of a codec has a tag type, `{Codec}{Field}Field`, in the codec's module. A profile that grows everything answers
  for every tag:

  ```rust
  impl<Tag> HoldsList<Tag> for MyProfile {
      type List<T> = Vec<T> where T: Debug + Clone + PartialEq;
  }
  impl<Tag> HoldsStr<Tag> for MyProfile { type Str = GrowStr; }
  impl<Tag> HoldsBytes<Tag> for MyProfile { type Bytes = MyBytes; }
  ```

- A container no longer takes a capacity from the profile, so `Bytes<const N>` becomes one type. `Heap` holds
  `GrowBytes` and `GrowStr`, and `HeapBytes<N>` and `HeapStr<N>` stay as types of their own, where `N` was advisory.
- `OriginStorage` no longer requires a storage trait, and its constructors take the tag where they took `N`:
  `fn bytes_from<Tag>(origin, view) -> Result<<Self as HoldsBytes<Tag>>::Bytes, CodecError>`, and `str_from` likewise.
  Write the return type as that projection, not as your container: the trait's `where Self: HoldsBytes<Tag>` keeps the
  compiler from normalizing it in the comparison. The body may build the container.
- A bound on a storage parameter names the codec: `S: {Codec}Storage`, where it was `S: CodecStorage`. That trait asks for
  what the codec and every codec it holds ask, so a site names one trait. A site generic over several codecs names each.
- `Inline` still holds each field at its bound. Nothing a program does with `{Codec}Owned<Inline>` or `{Codec}Owned<Heap>`
  changes, and the wire does not.
- Codec documents that mix `<data>` with `<sce:field>`, `<sce:flags>` or the other `sce:` field elements now read their
  fields in document order. They were read `<data>` first, so such a codec decoded from the wrong offsets with no error.
  No shipped document mixes them. Check yours: the wire of one that does changes to what its `sce:byte` says.

## A codec has one storing value, at any profile (ADR 0077 §7)

Landing: the commit that adds this section.

- `{Codec}In<S>` is the one storing type of a codec that takes a profile. `{Codec}<'a>` is it on `Lent<'a>`, which
  borrows bytes and text from the frame, and `{Codec}Owned<S>` is it at a profile that holds them. Both names keep
  working, and so does `{Codec}::decode(&mut cursor)`.
- A storing decode no longer needs the lent value in between. `{Codec}Owned::<Heap>::decode(&mut cursor)` and
  `decode_into` read the frame once, and give what `{Codec}::decode` then `try_into_owned_in::<Heap>()` give. The
  projection stays, for a value you already hold.
- A bound on a decode or a projection names the lifetime of the frame: `S: {Codec}From<'f>`, where it was
  `S: {Codec}Storage`. `{Codec}Storage` still names what the value needs. A site generic over every frame writes
  `for<'x> {Codec}From<'x>`.
- `CapacityExceeded` means the same at every profile. A storing decode past a capacity judges the frame, by the view
  where the tree has views and by the codec's lent form where it does not, so a malformed frame gets the error a view
  gives it. This was true only of a tree generated with a deployment.
- A codec that holds a list and no bytes now takes a profile and a lifetime, so a function that returns one spells
  `Foo<'_>`, and `Foo` has an `Owned` form where it had none. A bounded collection of such an element holds
  `FooOwned<Inline>`.
- A list in `{Codec}<'a>` is a `Bounded` of its bounds, as it already was in `{Codec}Owned`. Reading through it is
  unchanged. A value built by hand gives a list with `list.into()`.
- A value prints as `FooIn { .. }`: the type's name, so a log or a test that compares `Debug` text sees it.
- A profile written by hand has more to say:

  ```rust
  impl<Tag> HoldsList<Tag> for MyProfile {
      type List<T> = Vec<T> where T: Default + Debug + Clone + PartialEq;
  }
  impl Copying for MyProfile {}
  impl Fewest for MyBytes {
      fn fewest<const MIN: usize>() -> Self { /* MIN zeros */ }
  }
  ```

  `Copying` says the profile stores a field by copying it out of the frame. `Fewest` is what a value holds by default,
  which `Bounded` needs of every container. `T: Default` is the entries of a list a decode refills.
- `place_first` takes the list and no capacity: `place_first::<_, Key, MAX>(list)`, for the list of any profile. A list
  type of your own implements `HeldList`, and `SceList` gains `last_mut` and `remove_at`.
- A CBOR codec keeps its two types. Its `{Codec}<'a>` is its view, with no storing role, and `{Codec}Owned<S>` is what
  stores. `try_into_owned_in` bounds on `{Codec}From<'a>` as a positional codec's does.
- The wire does not change.

## A deployment is a type in a file of its own (ADR 0077 §7)

Landing: the commit that adds this section.

- A Rust tree no longer holds a capacity. `generate --deploy` and `ForgeCompileOptions::codec_capacities` still check
  what the deploy input says of a Rust tree, and refuse it as before, but the tree is the same bytes with it or without
  it. `Inline` holds each field at its bound. C11 is unchanged: its tree stores in arrays, so it is one deployment's.
- A deploy input with capacities no longer turns on a Rust tree's views. Generate the tree with `--views`
  (`ForgeCompileOptions::views`) where a deployment stores: a decode past a capacity judges the frame by the view, and
  without one by the codec's lent form, a whole value on the stack. A tree that relied on `--deploy` for its views loses
  `{Codec}View` until the flag is given.
- What a Rust node holds is a deployment, a type generated from the deploy input into a file of its own, which goes in
  the directory of the tree's modules:

  ```sh
  sce-codegen deployment --deploy mcu.yaml --name Mcu -o out/codecs codec_msg_put.scxml codec_request.scxml
  ```

  From Rust, `sce_build::compile_rust_deployment(&documents, &RustDeployment { name, capacities, gates, source },
  &options)` gives the file and the documents it read. Pass the documents the tree is generated from: the deployment
  answers for every field of every codec they hold or import, at the capacity the deploy input gives it or at its
  bound, so `Mcu` is a profile of every codec of the set.
- Declare the file as a module beside the codec modules, which it names as `super::<codec>`. Name the profile where
  `Inline` was: `{Codec}Owned<Mcu>`, and the eager form `{Codec}In<Lent<'a, Mcu>>`, which borrows bytes and text and
  holds lists at the deployment's capacity. Several deployments are several files, each its own type, in one build.
- A codec module the build compiles under a `cfg` of its own is answered for under the same one:
  `--gate codec_serial_envelope='feature = "codec-serial"'`, or `RustDeployment::gates`. Without it, the file names a
  module the build leaves out and does not compile.
- The file carries the source-hash header over the documents and the deploy input, so `--assert-unchanged` and `verify`
  see a changed capacity.
- A program that relied on `generate --deploy` to size `Inline` gets the bound there now, with nothing refused: it holds
  more than the deployment said. Move each use to the deployment's type.
- A capacity is refused as before (`codec/capacity-invalid`): one no form can hold under the codec's document, and one
  for a codec no document of the set is under the deploy input. A gate for no codec of the set, and a name that is not
  an upper camel case type name, are refused as usage.
- A deployment holds every field inline. A heap node's policy limit has no container yet: on `Heap` a field grows to its
  bound.

## A frame past `u32` has no size constant (ADR 0077 §7)

Landing: the commit that adds this section.

- A field at its length's whole width, `sce:max-size="4294967295"` for a `u32` length, makes a codec's largest frame
  pass `u32`. The generator counted that figure in `u32`: a debug build panicked and a release build wrapped to a small
  wrong number. It is now counted in `u64`.
- A codec whose largest frame passes `u32`, the narrowest `usize` and `size_t` of any target, states no
  `MAX_ENCODED_BYTES` in Rust (on the codec or its view) or C++, and its heap facade reserves nothing:
  `encode_to_vec` starts from an empty vector and `EncodeToBytes` from an empty slice, each growing to what is written.
  No target holds a buffer of that size, so a constant of it would only be a reservation of gigabytes.
- A site that passed such a codec's `MAX_ENCODED_BYTES` as a reserve hint stops compiling. Size from the value or from
  your transport's frame size instead. A codec whose largest frame fits `u32` is generated as before.
- `ImportContext::codec_max_bytes` and `LinkPoolSlotSmallerThanFramerMax::framer_max_bytes` are `u64`.

## A list states its bound only where the protocol does (ADR 0077 §7)

Landing: the commit that adds this section.

- `max-count` on `<sce:repeat>` and `max-depth` on `<sce:tlv-chain>` are optional. Drop either where the protocol
  bounds the list by nothing; keep it where it does. A list with none reads entries until its count, its end or its
  frame's end, and no default stands in for the bound: the 16 entries a list once fell back to are gone.
- `codec/tlv-chain-depth-unspecified` is gone. A chain without `max-depth` is a chain with no bound. A list with no
  bound whose entry can take no bytes is still refused (`codec/list-cannot-move`), since no frame ends its walk.
- Where it is stored is the deployment's to say:
  - Rust: `Inline` does not answer for such a list, so `{Codec}<'a>` and `{Codec}Owned<Inline>` of a codec that holds
    one do not compile. Name a profile that holds it, `{Codec}In<Lent<'a, Heap>>`, `{Codec}Owned<Heap>`, or a
    deployment's, and give the list a capacity in each deployment's `codecs:` block; a deployment that gives none is
    refused, naming the field. In a `no_std` build `DefaultStorage` is `Inline`, so name the deployment there.
  - Rust: such a codec's tree is generated with views (`--views`, `ForgeCompileOptions::views`), and is refused,
    naming the list, without them. A decode past a capacity judges the frame by the view, and the only other judge
    holds lists at their bound.
  - C11 holds every list in an array of its capacity: give the list one in the deploy input, or the codec is refused
    (`codec/capacity-invalid`, naming the field).
  - C++, Kotlin, Go and Python grow, and reserve nothing for a list with no bound.
- In Rust such a list's bound is `{ usize::MAX }` in `Bounded`, `Chain`, `Placed` and `BoundedIter`: the type holds
  the list with no second shape.
- The pseudocode line of a chain with no depth reads `tlv-chain max-depth none terminate <strategy>`, and the forge AST
  writes no `max_depth`.
- A gated C11 chain now refuses an entry past its deployment's capacity with `SCE_FORGE_CODEC_CAPACITY_EXCEEDED`. It
  wrote past its array before; the ungated chain already refused.
- No generated Rust item stands on `{Codec}<'a>`, the lent form at `Inline`, any more, since a codec with a list of no
  bound has none:
  - A codec's wire functions are on `{Codec}Wire`, which every codec has. For a positional codec it is a unit type
    that holds no value and takes no profile; for a CBOR or content-line codec, whose value takes no profile, it names
    that value's type. `{Codec}Wire::encode_source`, `::measure`, `::write_window`, `::tag_of`, `::input_<flag>`, and
    `SourceWrite` and `Measured<'_, {Codec}Wire, S>` of a positional codec. They were on `{Codec}<'a>`, or on `{Codec}`
    for one that borrows nothing. Rename `{Codec}::encode_source(..)` to `{Codec}Wire::encode_source(..)`;
    `value.encode(w)` is unchanged.
  - `try_into_owned_in`, `try_into_owned` and the origin projection are on the lent form at every profile,
    `{Codec}In<Lent<'a, D>>` with `D: {Codec}Storage`, and a view's `into_builder` fills one.
  - `try_as_borrowed` and `try_as_borrowed_into` of `{Codec}Owned<S>` give `{Codec}In<Lent<'_, S>>`: the lists stay as
    `S` holds them. They gave `{Codec}<'_>`, which copied each list into `Inline`'s and refused one longer than its
    bound there. At `S = Inline` the two are one type; a binding that names `{Codec}<'_>` at another profile names
    `{Codec}In<Lent<'_, S>>` or drops the annotation.
  - A codec module no longer imports the bare name of a borrowed codec it holds: it names that codec only as
    `{Child}Owned<S>`, `{Child}View`, `{Child}Wire` and `{Child}Parts`.
  - `try_collect_bounded` and `try_collect_lawful` take the decoded list of any profile.

## A byte string states its bound only where the protocol does (ADR 0077 §7)

Landing: the commit that adds this section.

- `sce:max-size` on a positional `tail` or `length-ref` field is optional. Drop it where the protocol bounds the field
  by nothing but the width of its length; keep it where the protocol states a smaller bound. No default stands in
  for it: the 256 bytes a field once fell back to are gone.
- A field's bound is what the document states met with what its length field can say: a `length-ref` whose length is
  a `uint8` and that states no `sce:max-size` is 255 bytes, one counted by a `uint16` 65535, and a `tail` with none is
  unbounded. A list counted by a field reads the same rule, so a `<sce:repeat count="n">` with no `max-count` and a
  `uint8` count is 255 entries; it was `{ usize::MAX }` in the previous section. A bound past `u32::MAX`, a `uint64`
  length with no `sce:max-size`, is held as none.
- Rust holds such a field as `Bytes<'a, { usize::MAX }>` or `Text<'a, { usize::MAX }>` where it has no bound, and at
  its width where its length bounds it. The bare `&'a [u8]` and `&'a str` a field without a bound once had are gone;
  `.into_inner()` gives the slice, and a slice converts with `Bounded::new`, which checks only the fewest.
- Where it is stored is the deployment's to say, as for a list:
  - Rust: `Inline` does not answer for a byte string with no bound, so `{Codec}Owned<Inline>` of a codec that holds
    one does not compile; name `Heap` or a deployment that gives the field a capacity. The lent form borrows it, so
    `{Codec}<'a>` decodes such a codec at `Inline`, and its tree needs no views.
  - Rust: the lent form's methods ask `D: {Codec}LentStorage`, which names only the lists of the codec and of those it
    holds; a bound written as `D: {Codec}Storage` on the lent form names `{Codec}LentStorage`.
  - C11 holds a byte string and a text in an array of its capacity: give the field one in the deploy input, or the
    codec is refused (`codec/capacity-invalid`, naming the field).
  - C++, Kotlin, Go and Python grow.
- A broadcast log refuses an element whose codec holds a byte string with no bound
  (`broadcast-log/element-size-unbounded`), since a slot holds the largest frame.
- `MAX_ENCODED_BYTES`, C11's `<CODEC>_MAX_BYTES` and Go's reserve of a codec that embeds a body are the body's own
  largest frame. They counted each `<sce:embed>` as 256 bytes, so they were above the frame for a small body and below
  it for a large one: `codec_nested_parent` is 3296, not 2710. A buffer sized from the old constant could refuse a frame
  of the language with `SCE_FORGE_CODEC_BUFFER_OVERFLOW`; regenerate and size from the new one.

## A CBOR string states its bound only where the protocol does, and a codec Inline does not hold names its profile (ADR 0077 §7)

Landing: the commit that adds this section.

- A CBOR map's `string` or `bytes` entry with no `sce:max-size` has an owned mirror, as a bounded one does. The map
  holds it as `Text<'a, { usize::MAX }>` or `Bytes<'a, { usize::MAX }>`, where it was a bare `&'a str` or `&'a [u8]`:
  `.into_inner()` gives the `str` or slice. The mirror `{Codec}Owned<S>` holds it in what `S` answers for its tag, and
  `Inline` answers for none, so store it at `Heap` or at a deployment that gives the entry a capacity in its `codecs:`
  block. A deployment that gives none is refused, naming the entry.
- A deployment's `codecs:` block now sizes a CBOR entry, by the entry's id. A capacity on an exact-length byte string
  (`sce:length`) is refused, since a form stores no variable length of it.
- C11: `sce_forge_cbor_read_text` and `sce_forge_cbor_read_bytes` take the bound and the capacity,
  `(cursor, max_size, capacity, dst, len)`, where they took one size. A string past the bound is
  `SCE_FORGE_CODEC_CBOR_OUT_OF_RANGE` and one inside it and past the capacity `SCE_FORGE_CODEC_CAPACITY_EXCEEDED`; pass
  `SIZE_MAX` for no bound. A generated C11 CBOR codec with an entry of neither a bound nor a capacity is refused, as
  before, and one given a capacity holds the entry in an array of it.
- A codec that `Inline` does not hold, because it or a codec it holds has a list, a byte string or a text with no bound,
  has no default profile, on every target:
  - `try_into_owned()` is not generated for it; call `try_into_owned_in::<S>()` with the profile.
  - `{Codec}Owned` and `{Codec}OwnedVariant` take the profile as an argument with no default: `{Codec}Owned<Heap>`,
    `{Codec}Owned<Narrow>`. The CBOR mirror's struct likewise.
  - With no allocator the default profile is `Inline`, and these named it there whether or not they were used: a codec
    with a list of no bound, from the previous two sections, did not compile in a `no_std` build. Every codec `Inline`
    holds keeps its default.

## A repeated content-line property says it repeats (ADR 0077 §7)

Landing: the commit that adds this section.

- `sce:repeated="true"` marks a content-line property that may occur on several lines, and `sce:max-count` bounds the
  lines beside it. Add `sce:repeated="true"` to every entry that writes `sce:max-count`: one that writes `sce:max-count`
  alone is refused (`validation/attribute-rule-violated`, naming `sce:repeated`). `sce:max-count` meant both until now,
  which left a property the protocol repeats with no bound no spelling.
- The generated code is unchanged: a repeated property is the same list as before.
- `sce:max-count` is still required beside `sce:repeated`, as `sce:max-size` on a text and `sce:max-values` beside
  `sce:separator` are; a content-line list or text with no bound is the next landing.
- The pseudocode line of a repeated entry reads `repeated max-count N`.

## A content-line value is held at a storage profile (ADR 0077 §7)

Landing: the commit that adds this section.

- The Rust value of a content-line codec is `{Codec}In<S>`, generic over the storage profile `S` as a positional
  codec's is, and `{Codec}` is `{Codec}In<DefaultStorage>`, so `{Codec}::decode` and `{Codec}::new()` read as before.
  Each text, list of lines, line of values and line record is held in what `S` answers for its tag; a line record is
  `{Codec}{Field}LineIn<S>`, with `{Codec}{Field}Line` at the default profile. A content line is unescaped as it is
  read, so the value has no lent form.
- A field is no longer a `heapless::String<N>` or a `heapless::Vec<_, N>`. Build a text with `SceStr::from_view` and
  push a line with `SceList::try_push`; read a text with `as_str()`. At `Inline` the containers are `InlineStr<N>` and
  `heapless::Vec<_, N>` at the bounds as before, and at `Heap` they grow: name `{Codec}In<Inline>` where a target has
  no heap.
- A decode at a profile whose capacity is below a bound reads the frame on and answers `CapacityExceeded` once it
  has parsed whole; a line past its protocol's bound is still `LineTooLong` or `LineTooMany`.
- The static functions (`encode_source`, `write_source`, `count_source`, `measure`) are on `{Codec}Wire`, a unit type,
  where they were on `{Codec}`; `value.encode(w)` is unchanged.
- `HoldsStr::Str` asks for `Default`, the empty text, which every text container in the runtime has; a profile of
  your own that holds a text in a type of its own gives it one.

## A content-line text or list states its bound only where the protocol does (ADR 0077 §7)

Landing: the commit that adds this section.

- `sce:max-size` on a content-line `string`, `sce:max-values` beside `sce:separator` and `sce:max-count` beside
  `sce:repeated="true"` are optional. Without one the protocol states no bound: the text is as long, and the list as
  long, as the sender writes it. A document that writes them reads as before.
- Rust: a codec with such an entry has no default profile, as a positional or CBOR codec with a field of no bound has
  none, so `{Codec}` is not generated for it. Name `{Codec}In<Heap>`, or a deployment's profile that gives the entry a
  capacity. The line writer takes `usize::MAX` for no bound.
- A deployment's `codecs:` block now sizes a content-line codec, by the id each container's tag is named by: the
  entry's id for its text, its lines or the values of its one line, `<id>_value` for the text of one value of a list,
  and `<id>_values` for the values of one line record. A capacity past the bound, or naming no text or list of the
  codec, is refused.
- Rust: the encode of a repeated property refuses more lines than its `sce:max-count` with `LineTooMany`, as every
  other backend's does. It wrote them before, a frame the decode then refused; a list at `Inline` cannot hold more,
  so only a growing profile or a source of your own reaches it.
- Go, C++, Kotlin and Python: the generated code passes the runtime's named "no bound" (`codec.Unbounded`,
  `SCE::Forge::ContentLine::kUnbounded`, `ContentLine.UNBOUNDED`, `content_line.UNBOUNDED`) where the protocol states
  no number, and checks a count only where there is one. A runtime caller of the line reader or writer can pass the
  same name.
- C11 refuses a content-line codec with such an entry at generation (`codegen/unsupported`), naming the entry and the
  declaration it lacks: it holds each text and list in an array of its bound. It refuses a deployment's capacity of a
  content-line container too, naming it, rather than hold the entry at its bound; taking one is the next landing.
- C11 CBOR: `{CODEC}_MAX_BYTES` counts a string the deployment gives a capacity at that capacity. It counted one with
  no bound as empty, so a buffer of that size overflowed on a map holding the text.
- A broadcast log whose element is such a codec is refused (`broadcast-log/element-size-unbounded`), naming the entry
  and the declaration it lacks, as one with a positional or CBOR field of no bound is.

## C11 holds a content-line text or list at a deployment's capacity (ADR 0077 §7)

Landing: the commit that adds this section.

- A deployment's `codecs:` block sizes a C11 content-line codec as it sizes a Rust one, by the id each container's tag
  is named by (`<id>`, `<id>_value`, `<id>_values`). Each array is that capacity, or the bound where the deployment
  gives none; a container with neither is refused at generation (`codegen/unsupported`), naming it. A codec C11
  refused before for a text or list of no bound generates once its deployment gives each such container a capacity.
- The runtime's readers take the bound and the capacity, as the CBOR ones do: `sce_forge_cl_property_read_string(p,
  max_size, capacity, text, out, len)`, `sce_forge_cl_property_read_param_string(p, max_size, capacity, out, len)`
  and `sce_forge_cl_property_read_strings(p, separator, max_values, values_capacity, max_size, size_capacity, text,
  out, lens, count)`, where the parts are `size_capacity` apart. Pass `SIZE_MAX` for no bound, and the old size as
  both where a caller held a value at its bound. A value past the capacity is read whole and answers
  `SCE_FORGE_CODEC_CAPACITY_EXCEEDED` after the line's own refusals; `sce_forge_cl_note_capacity(status, &over)` turns
  that into a flag so a caller reads on. A character is held whole or not at all.
- A generated decode of a component past a capacity reads it whole and answers `SCE_FORGE_CODEC_CAPACITY_EXCEEDED`
  only when no rule refuses it, a required entry's absence included, as Rust does; `*out` then holds no value to
  read. An encode refuses a length or a count past what its array holds, rather than read past it.
- `{CODEC}_MAX_BYTES` of a content-line codec is measured at what is held, as a CBOR codec's is.
- `sce_forge_cl_scan_param_value_as` takes a `sce_forge_cl_param_sink_t`, and `sce_forge_cl_scan_param_value` is gone:
  read a string parameter with `sce_forge_cl_property_read_param_string`.

## A C11 CBOR map past a capacity is read whole (ADR 0077 §7)

Landing: the commit that adds this section.

- `sce_forge_cbor_read_text` and `sce_forge_cbor_read_bytes` step over a string past `capacity` and judge it: a text
  that is not UTF-8 is `SCE_FORGE_CODEC_INVALID_UTF8` and one past the input `SCE_FORGE_CODEC_NEED_MORE_BYTES`, where
  both answered `SCE_FORGE_CODEC_CAPACITY_EXCEEDED` at its head. Any other is still `CAPACITY_EXCEEDED`, with `*len`
  0 and the cursor after it. A caller of its own that reads a map on past it notes it with
  `sce_forge_codec_note_capacity`.
- A generated C11 CBOR decode of a map past a capacity answers `SCE_FORGE_CODEC_CAPACITY_EXCEEDED` only when the
  map's own rules admit it: a key given twice is `CBOR_MALFORMED` and a required key absent
  `CBOR_REQUIRED_KEY_MISSING`, as Rust answers them.
- `sce_forge_cl_note_capacity` is `sce_forge_codec_note_capacity`, in `sce/forge/codec.h`, the one helper every
  encoding notes a capacity through.

## A C11 positional frame past a capacity is read whole (ADR 0077 §7)

Landing: the commit that adds this section.

- A generated C11 positional decode of a frame past a capacity a deployment gives answers
  `SCE_FORGE_CODEC_CAPACITY_EXCEEDED` only when the frame's own rules admit it, as Rust's view judges it: a later
  field past its bound is `LENGTH_OUT_OF_RANGE`, a frame that ends inside an entry `NEED_MORE_BYTES`, a text that is
  not UTF-8 `INVALID_UTF8`. It answered `CAPACITY_EXCEEDED` at the first field past what it held. On that status
  `*out` holds no value to read; the cursor moves as it does on any other refusal of the decode.
- A codec that holds another notes the other's capacity and reads on, so the same holds through an embed, a list or a
  chain of bodies.
- `sce/forge/codec.h` adds `sce_forge_codec_hold(dst, capacity, src, n, &over)`, which holds `n` bytes or notes the
  capacity, and now includes `<string.h>`.
- A codec no capacity reaches, which is every codec of a tree generated without a deployment, is generated exactly
  as before.

## A deployment on a heap node holds a field to its policy limit (ADR 0077 §7)

Landing: the commit that adds this section.

- The deploy input takes `codec_storage: heap` beside `codecs:`, saying the deployment's node has an allocator. Absent,
  or `inline`, it is the deployment a file was before: every field in an array.
- On a heap node a field is held on the heap to what it holds, the capacity the `codecs:` block gives it (its policy
  limit) or else its bound, and refused past it with `CodecError::CapacityExceeded`, read whole first, as an inline
  node refuses past its array. A field the protocol bounds by nothing and the deployment limits by nothing grows, where
  an inline deployment is refused for it.
- The runtime, under `alloc`, adds the containers: `CappedVec<T, N>`, `CappedStr<N>` and `CappedBytes<N>`, which grow
  and refuse past `N`, and `GrowVec<T>` beside `GrowStr` and `GrowBytes`. They dereference to a slice or a `str`.
  `HeapStr<N>` and `HeapBytes<N>` keep `N` advisory.
- `RustDeployment` gains `storage: NodeStorage`; a caller that builds one names it or takes `..Default::default()`,
  which is `Inline`.

## A Rust algorithm writes the list or bytes it returns into a destination (ADR 0082 step 2)

Landing: the commit that adds this section.

- A generated Rust algorithm that returns a `list<T>` or `bytes` takes one more parameter, last, named as the body's
  buffer is: `&mut SceOwnedList<T, N>` or `&mut SceBytes<N>`. It empties the destination, writes the list into it, and
  returns `Result<(), E>` with the `E` it returned before. On the tier with no allocator the `N` elements then live
  where the caller put them, never in the algorithm's frame or its return.
- A call `let list = f(a, b)?;` becomes `f(a, b, &mut list)?;`, with `list` a `SceOwnedList<T, N>` (or `SceBytes<N>`)
  the caller keeps, made once with `::new()`. The algorithm empties the destination with `clear()` and then reserves
  its bound in it with `reserve(N)`, as the C++ and Go algorithms reserve theirs, before it writes. On the heap tier
  the first call into a destination allocates `N` elements once, and a caller that hands the same destination to every
  later call allocates no more: `clear()` keeps the room, and `reserve(N)` finds it there. What the destination holds
  after a failed call is not specified; read it only after `Ok(())`.
- Keep the destination where the caller keeps its own state, one per writer, not in a local of the function that
  makes the call. A destination made afresh for each call allocates its bound on every call. (Before the algorithm
  reserved its bound it grew the destination one push at a time, as a `Vec` grows: a COBS encode of a 64-byte frame
  into a new `SceBytes<N>` allocated five times.) A kept destination allocates once:

  ```rust
  struct Writer { frame: SceBytes<MAX_FRAME> }

  impl Writer {
      fn frame_of(&mut self, payload: &[u8]) -> Result<&[u8], CapacityExceeded> {
          cobs_encode(payload, &mut self.frame)?; // emptied and refilled, its reservation kept
          Ok(self.frame.as_slice())
      }
  }
  ```

- The reservation is the algorithm's declared bound (`returns-max-size`), not the output's length: a destination
  holds that many elements on the heap after its first call, however short the output was. To make the one allocation
  where the destination is made rather than at the first call, make it with `with_capacity`:
  `SceBytes::<N>::with_capacity(N)` or `SceOwnedList::<T, N>::with_capacity(N)`. Code that reserved through
  `SceBytes::<N>::try_from_vec(Vec::with_capacity(max))?` can write `SceBytes::<N>::with_capacity(max)`, which names no
  `Vec` and so is the same call on both tiers. On the tier with no allocator the `N` elements
  are inline, and `with_capacity` and `reserve` do nothing.
- `SceBytes<N>` (`BoundedList<T, N>`), `SceOwnedList<T, N>`, `HeapList<T, N>` and `InlineList<T, N>` gain
  `with_capacity(n)` and `reserve(additional)`, each cut to what the bound leaves (`N` minus the length), so a
  reservation never passes the type's bound; the heap forms reserve exactly that, the inline forms nothing.
  `BoundedList::extend_from_slice` makes room for the whole slice before it copies, and `from_slice` and
  `try_from_iter` make room for what they are given, so neither grows its list one element at a time.
- An input may not be the destination: `f(list.as_slice(), &mut list)` does not borrow-check. Write into a second
  list and, on success, swap the two (`core::mem::swap`), which on the heap tier moves three words. On the inline
  tier copy the elements back instead, since a swap of two inline lists moves their whole bound.
- `SceOwnedList` and `SceBytes` gain `clear()`.
- Generated statecharts and the Mesh library call the new signature already. C11 and the heap backends (C++, Go,
  Kotlin, Python, Swift) are unchanged in this landing.

## A C11 algorithm writes the list or bytes it returns into a destination (ADR 0082 step 3)

Landing: the commit that adds this section.

- A generated C11 algorithm that returns a `list<T>` or `bytes` takes one more parameter after the declared ones, named
  as the body's buffer is: `<symbol>_list_t *` (`{ T items[N]; size_t len; }`) or `<symbol>_bytes_t *`
  (`{ uint8_t bytes[N]; size_t len; }`). A `may-fail` one also takes `sce_forge_algorithm_failure_t *`, last, and records
  its failure there. It returns `bool`: whether it wrote the destination.
- `<symbol>_result_t`, `<symbol>_take` and `<symbol>_within` are gone for these algorithms. A scalar or record return
  keeps its `<symbol>_result_t` and `<symbol>_take` as before.
- A call `T_result_t r = f(a, b); if (!r.ok) …; use(r.items, r.len)` becomes
  `f_list_t out; sce_forge_algorithm_failure_t failure = { false, SCE_FORGE_ALGORITHM_OVERFLOW };
  if (!f(a, b, &out, &failure)) { … failure.error … } use(out.items, out.len)`. Without `may-fail` there is no `failure`
  argument and `false` means the list did not fit its bound.
- The destination is yours to place: a static object, a member of your own state, or the heap. The algorithm takes no
  bound from its own frame, so a C11 algorithm is no longer refused a list larger than 256 KiB. What the destination
  holds after `false` is not specified.
- An input may not be the destination: the body reads its inputs while it writes.
- `sce_forge_algorithm_held_within(failure, len, capacity)` is new in `sce/forge/algorithm.h`: whether a list of `len`
  fits `capacity`, recording the capacity failure when it does not.
- A generated C11 statechart calls the new signature already. It still holds the list on its stack at the call, and is
  still refused a list larger than 256 KiB there.

## A C11 statechart holds the storage of its calls and loops in the machine (ADR 0082 step 4)

Landing: the commit that adds this section.

- A generated C11 statechart that calls an algorithm returning a list, calls one through an adapter that copies the
  machine's records, or runs a `<foreach>` has one more member, `scratch`: a struct of one union for the calls and one
  for each depth of loop. The machine's `sizeof` grows by its largest call and its deepest nest of loop copies, at the
  bounds it was built with. No function's frame grows with a list's bound any longer.
- A machine built at a large bound is large. Place it in static storage or on the heap, not in a local of a function:
  that was always true of its lists, and now holds of the storage of its calls too.
- The machine's header includes the header of each algorithm whose types `scratch` holds, so a host that includes the
  machine's header sees those algorithms' declarations. Every such header was generated beside the machine already and
  is included through the same path.
- The machine is no longer refused a list larger than 256 KiB. `sce-codegen --limit` takes any bound for C11, as it
  does for every other backend.
- Nothing a host calls changed: the machine's functions, its readers and its saved form are as they were.

## A codec whose list states no bound has no eager form at the default profile (ADR 0077 §7)

Landing: the commit that adds this section.

- A Rust codec with a `<sce:repeat>` or `<sce:tlv-chain>` that states no `max-count` or `max-depth`, or that holds such
  a codec, and to which the generation gives no capacity, is generated with no `{Codec}<'a>` and, for a variant, no
  `{Codec}Variant<'a>`. Each was `{Codec}In<Lent<'a>>`, whose `Lent<'a>` holds lists as `Inline` does, and `Inline`
  holds no list of no bound, so no code could use it: a use failed to compile with an unsatisfied `HoldsList` bound.
  Code that names it now fails with the name not found.
- Name the eager form at a profile that holds the lists: `{Codec}In<Lent<'a, D>>`, `D` a deployment's profile or
  `Heap`, and its arms `{Codec}VariantIn<Lent<'a, D>>`. Its functions are called the same way, as
  `{Codec}In::<Lent<'a, D>>::decode(..)`. A program that used its own alias for it, as a `lent` module of
  `pub type Msg<'a> = MsgIn<Lent<'a, Node>>` does, changes nothing.
- A codec whose lists all have a bound or a capacity is generated as before, and so is every C++, Go, Kotlin, Python,
  Swift and C11 codec.
- SCE's own Zenoh fixtures moved to the protocol's bounds in the same landing: a reject vector that refused a ninth
  extension of a chain of depth 8 now belongs to `codec_chain_depth_plain` and `codec_chain_depth_gated`, which state
  a depth. A consumer's documents are its own; nothing here changes what they state.

## Every text and byte string states its bound in its type, and the forge AST writes it there (ADR 0086 §1.4)

Landing: d689744af4 (the refusal); fec8eb67bc with f9b2ba2582 (an event schema field's AST form); 0a4c8547a3 and
d9ab59ea12 with ba7d30289e (an algorithm's and a statechart variable's AST form).

- A `string` or `bytes` with no bound is refused wherever it is held: an event schema's field, a list's element, a
  `sce-static` variable, an algorithm's return and local. A schema field or a variable is refused with
  `validation/attribute-rule-violated` on its `sce:type`, naming the place in the type that lacks the bound. Write
  the bound in the type, the most bytes any value takes:

  ```xml
  <!-- before -->
  <data id="label" sce:type="string" sce:direction="in"/>
  <!-- now -->
  <data id="label" sce:type="string[64]" sce:direction="in"/>
  <data id="digest" sce:type="bytes[64]" sce:direction="in"/>
  ```

  An algorithm's parameter is the one exception: it views its argument, which holds the bound, so its outermost
  `string` or `bytes` stays bare. A `sce:max-size` beside the type is still read as the bracket, with
  `validation/bound-attribute-superseded` asking for the bracket; `sce-codegen bound-spelling <document>` prints the
  document rewritten.
- The forge AST (`apis/forge-ast.v1.schema.json`) writes a bounded text as `{"string": 64}` and a bounded byte string
  as `{"bytes": 64}`, where it wrote the bare `"string"` / `"bytes"` with the number beside it (`max_size` on a
  schema field, `capacity` on a variable or a local, `returns_max_size` on a return). The
  other constructors take the same shape: `{"optional": "int64"}`, `{"record": "Item"}`,
  `{"list": {"string": 8}, "max": 4}`. The number is the one the build holds; a `[name=N]` bracket crosses as `N`. A
  scalar stays a bare string (`"uint32"`, `"bool"`, `"enum:Mode"`).
- The positions with this shape are the definitions `ValueType` (an event schema's `fields[].sce_type`) and
  `WrittenType` (an algorithm's parameter `type`, `return_type` and local `type`, and a variable's `value_type`).
  `WrittenType` may leave a bound out, as an algorithm's parameter does, and is then the bare `"string"`, `"bytes"` or
  `{"list": "uint8"}`. A codec's entry and field (`EntryType`, `SceType`) keep the bare string and `max_size`. The
  keys `capacity`, `limit`, `returns_max_size` and `returns_limit` are gone from an algorithm and a variable: the
  bound is inside the type.
- A reader that took `sce_type` as a string matches on its JSON kind:

  ```rust
  match &field["sce_type"] {
      Value::String(scalar) => Ty::Scalar(scalar.clone()),
      Value::Object(o) if o.contains_key("string") => Ty::Text(o["string"].as_u64().unwrap()),
      Value::Object(o) if o.contains_key("bytes") => Ty::Bytes(o["bytes"].as_u64().unwrap()),
      Value::Object(o) => composed(o), // "optional", "record", or "list" with "max"
      _ => unreachable!("the schema admits no other kind"),
  }
  ```

## A Rust machine holds a list's bound in its type (ADR 0086 §7.4)

Landing: the commit that adds this section; the Rust trees are regenerated after it.

- A generated Rust `sce-static` machine holds every `list<T>[N]` in `sce_portable_bytes::BoundedList<T, N>`, where it
  held a `Vec<T>`: a list variable, the published `<Machine>Data` struct's member of one, a payload struct's list field
  and a list inside a composed record. A crate that compiles a generated machine holding a list depends on
  `sce-portable-bytes` (with its `alloc` feature where it has an allocator, as `sce-rust-runtime`'s `std` selects).
- Reading is unchanged: a `BoundedList` derefs to `[T]`, so `.len()`, `.iter()`, indexing, `for x in &list` and a
  reader that answers `&[T]` compile as before. A list compares with a slice or an array reference
  (`assert_eq!(data.items, &[a, b])`), not with a `Vec` (`vec![a, b]`): write the comparison against `&[..]`.
- A consumer that builds a value holding a list (a payload it injects with `raise_<event>`, a `Data` it compares) builds
  it with `BoundedList::from_slice(&[..])?`, `BoundedList::try_from_iter(..)?` or `push`, each refusing past `N`, or
  `BoundedList::widened(&list)` from a list of a smaller bound, which compiles only where the bound fits.
- A machine built `--no-std` reads a composed payload too: its lists are held inline, so the `rust no_std` refusal
  of a composed read and copy is gone.
- A saved state is unchanged on the wire. `sce_rust_runtime::saved_state::bounded` reads a list into the
  `BoundedList` its caller names and takes no capacity argument; its bound is the type's.

## A text and a byte string have one type each, bounded on every profile (ADR 0086 §7.4)

Landing: the commit that adds this section.

- `sce_portable_bytes::SceString<N>` is a type of its own, no longer an alias of `HeapStr<N>` (with an allocator) or
  `InlineStr<N>` (without). `from_text` and `try_push_str` refuse past `N` bytes with `CapacityExceeded` on every
  profile, where the heap form took any length. `held`, `widened`, `as_str`, `new`, `CAPACITY`, `Display`,
  `Deref<Target = str>` and `== &str` are as they were. Code that relied on a `SceString<N>` holding more than `N`
  under `alloc` now meets the refusal: give the place the bound its values need.
- `sce_portable_bytes::BoundedText<N>` is gone: write `SceString<N>`, whose API it was. `sce_rust_runtime::BoundedText`
  goes with it, and `PayloadValue::text::<N>()` answers a `SceString<N>`.
- `sce_portable_bytes::SceBytes<N>` (and `sce_rust_runtime::SceBytes<N>`) is `BoundedList<u8, N>`, no longer an alias
  of `HeapBytes<N>` / `InlineBytes<N>`. `from_slice`, `push` and `extend_from_slice` refuse past `N` on every profile
  (an `extend_from_slice` past it appends nothing); `new`, `clear`, `as_slice` and `Deref<Target = [u8]>` are as
  they were, and `widened` copies one of a smaller bound. `BoundedBytes<N>` is gone: write `SceBytes<N>`.
- A codec's storage profiles are unchanged: `HeapStr`, `InlineStr`, `HeapBytes` and `InlineBytes` keep their names
  and their reading (the heap form's `N` advisory, as a foreign protocol's bound is). A codec's owned form never
  named `SceString` or `SceBytes`, so a codec consumer changes nothing; code that passed a `SceBytes<N>` where a
  codec's `HeapBytes<N>` was asked for converts with `HeapBytes::from_slice(bytes.as_slice())`.
- `SceString<N>` is no longer a codec text container: it implements neither `sce_forge_runtime::storage::SceStr` nor,
  through it, `HeldStr`, and `SceBytes<N>` no longer implements `SceByteBuf`. Each was the container it aliased. Code
  that used the text type through the codec's trait (`<SceString<64> as SceStr>::from_view(s)?`, or a
  `T: SceStr` instantiated at `SceString<64>`) no longer compiles. Build the text with its own constructor, whose
  `CapacityExceeded` converts into `CodecError` through `?`, and read it with `as_str()`:

  ```rust
  // before
  let name = <SceString<64> as SceStr>::from_view(view)?;
  // now
  let name = SceString::<64>::from_text(view)?;
  ```

  Where the value is a codec's own field, name the codec's container instead (`HeapStr<N>` / `InlineStr<N>`,
  `HeapBytes<N>` / `InlineBytes<N>`), which keeps `SceStr` and `SceByteBuf`.

## `sce_forge_runtime::algorithm::within` is gone (ADR 0086 §7.4)

Landing: the commit that adds this section.

- `within(items, capacity)` held a list an algorithm returned to the bound of the `Vec` a Rust machine kept it in. A
  machine now keeps it in a `BoundedList<T, N>`, and generated code copies it with
  `BoundedList::from_slice(list.as_slice())?`, whose type holds the bound and whose `CapacityExceeded` converts into
  `AlgorithmError::CapacityExceeded` through `?`, the failure `within` answered. No generated code calls `within`.
- Code of a consumer's own that called it writes the same: `BoundedList::<T, N>::from_slice(items)?` where the place's
  type names `N`, or `if items.len() > capacity { return Err(AlgorithmError::CapacityExceeded) }` where only a number
  is known.

## A Rust machine holds a text and a byte string in their bounded types (ADR 0086 §7.4)

Landing: the commit that adds this section; the Rust trees are regenerated after it.

- A generated Rust `sce-static` machine holds a `string[N]` variable, and a record's `string[N]` field, in
  `sce_portable_bytes::SceString<N>`, where it held a `String`, and a `bytes[N]` variable or field in
  `sce_portable_bytes::SceBytes<N>`, where it held a `Vec<u8>`, an optional one in `Option` of the same. The published
  `<Machine>Data` struct, the machine's records and a child's `<Machine>InvokeParams` change with them. A reader that
  answers `&str` or `&[u8]` is unchanged.
- A text compares with a `&str`, a `str`, a `String` and a text of any bound in either order (`data.title == "beta"`,
  `"beta" == data.title`); a byte string compares with a slice, an array reference and a byte string of any bound. A
  value a consumer builds for one of these places is `SceString::from_text("beta")?` or `SceBytes::from_slice(b"..")?`,
  each refusing past the place's bound, or `held` for a value already within it.
- A text and a list format with `{:?}` as the text and the elements do (`"beta"`, `[1, 2]`), so a machine's log
  reads as it did.
- `sce_rust_runtime::saved_state::{bounded_string, bounded_bytes, record_bounded_string, record_bounded_bytes}` take
  no capacity argument and answer the bounded type the caller names, refusing past its bound as they did; a saved
  state is unchanged on the wire. `SceString<N>` is a `SavedValue`.
- `sce_forge_runtime::algorithm::bounded` is gone: no generated code calls it. Write `SceString::<N>::from_text(text)?`
  or `SceBytes::<N>::from_slice(bytes)?`, whose `CapacityExceeded` converts into `AlgorithmError::CapacityExceeded`
  through `?`, the failure `bounded` answered.
- An event payload's struct, and a host-run invocation's request and result, keep their text as
  `sce_rust_runtime::SceString` in this landing.

## A Rust machine builds a text by checked constructors and never cuts one (ADR 0086 §7.4)

Landing: the commit that adds this section; every Rust tree is regenerated after it.

- A generated machine names the bounded types through the runtime it already depends on,
  `sce_rust_runtime::portable::{SceString, SceBytes, BoundedList, sce_text, sce_bytes}`, a re-export of
  `sce-portable-bytes` whole; a crate that holds a machine depends on `sce-rust-runtime` alone. A schema unit, a
  forge unit, still names them `::sce_portable_bytes`: the two paths are one type.
- `SceString::held` and `BoundedList::held` are gone: no value is cut to fit a bound. A literal is built by
  `sce_text!(N, "…")` or `sce_bytes!(N, b"…")`, which a literal past `N` does not compile; a value is built by
  `from_text` / `from_slice`, which refuse it, by `"…".parse()`, or by `widened` from one of a smaller bound.
- An id a `<send idlocation>` or an `<invoke idlocation>` writes into a string variable is held to that variable's
  bound as any text written to it is: one past it is refused, raises error.execution, and the send sends nothing
  or the invocation does not start.
- `sce_rust_runtime::saved_state::record_bounded_string` is gone: a record's text field is read by `record_field`,
  whose `SceString<N>` holds the bound itself.
- An event payload's struct and a host-run invocation's request and result are unchanged: they move to the bounded
  types with ADR 0086 section 4.4 on every lane at ADR 0085 landing 4.

## A Rust decode reads a frame past a capacity once, and needs no view for it (ADR 0077 §7, amendment of 2026-11-05)

Landing: the commit that adds this section; every Rust tree is regenerated after it.

- A storing decode past what its profile holds reads the frame on, holding what fits, and answers `CapacityExceeded`
  once the frame is read whole and every refusal of its own has had its turn. A frame gets the answer it got before;
  the decode no longer reads it a second time, by a view or by the lent form, so no second form's value takes room in
  the decode's stack frame. The earlier sections that say a decode past a capacity judges the frame by the view, or
  by the lent form without one, no longer hold.
- A Rust tree of a codec with a list of no bound is no longer refused without views. Generate it with `--views` where
  the code reads a view, not to make a deployment's decode correct.
- On `CapacityExceeded`, as on every `Err`, `decode_into` leaves the destination not to be read; each field of it
  holds what its type says, and a list read past its capacity keeps the entries it held.
- `SceList` has a provided method, `is_full`, which a list of a consumer's own profile implements where it has a
  capacity (the default, `false`, is a list that grows). A list that has a capacity and does not implement it still
  holds what fits, but keeps no entry of a kind a gate reads in place of another past its capacity.
- A chain whose gated kinds outnumber what the profile holds of it leaves its group at the default; where the group
  builds no list or body after the chain the decode reads on, so a frame cut after the chain is `NeedMoreBytes`, as
  on a profile that holds more.
- A C11 decode notes the kinds a later gate asks of a chain on each entry it reads, so a chain the deployment holds
  fewer entries of than its walk reads decides those gates by every entry the frame gave, not by the entries its
  array kept. The `_has_<chain>_<kind>` locals are declared before the chain and set in its loop.
- `sce_forge_runtime::content_line::note_capacity` is also `sce_forge_runtime::codec::note_capacity`, one function.

## An intrusive queue links nodes the runtime defines (ADR 0088)

Landing: the commit that adds this section; the Rust, C++ and C11 queue trees are regenerated after it.

- A queue document writes `<sce:intrusive/>`. One that still writes `<sce:intrusive link-field="…"/>` is refused with
  `queue/intrusive-link-field-removed` (stage validation), whose fix is `remove_fields` on `sce:intrusive` with the
  field `link-field`. `queue/intrusive-link-field-missing` and `queue/intrusive-link-field-not-u32` are retired.
- The element is a value and carries no link: drop the `uint32` field the attribute named from the element codec,
  unless something other than the queue reads it. An element no longer writes an index onto the wire.
- Build the runtime's node over the element, and read the element as its `value`. Rust: an array of
  `<Queue>Node` (`sce_forge_runtime::queue::intrusive::Node<T>`), each made by `Node::new(value)`, passed to the
  queue's `unsafe fn new(nodes, len, stub)`; the `<Queue>Link` marker and the `Link` trait are gone, and the queue is
  `Mpsc<T, MANY_CONSUMERS>`. C++: an array of `<Queue>Node` (`SCE::Forge::Queue::Node<T>`, made from a value or by
  default, not copyable), and the queue is `IntrusiveMpsc<T, MANY_CONSUMERS>` over `Node<T>*`. C11: an array of
  `<element>_node_t`, which the queue header defines once per element (`value`, then `next`), passed to
  `<queue>_init`.
- A node popped from one queue may be pushed to another over the same element; it is in one queue at a time. Push
  and pop still name a node by its index in the caller's array.

## A C++ codec printed from its plan presents its elements through accessors (ADR 0081 step 4)

Landing: the commit that adds this section; every C++ tree is regenerated after it. It moves the simplest positional
codecs: those whose elements are all integers or flag sets, with no element derived, gated or refused, and no list,
body, variant or flag input (`cpp_source::unlowered` names, per codec, the first form that keeps it where it was).
Every other C++ codec is unchanged until the landing that moves it.

- A value of a moved codec reads an element by its accessor: `frame.msgId()` where it read `frame.msgId`. A flag's
  getter and setter (`header.N()`, `set_N`) are unchanged.
- It is made by its constructor, its elements in declaration order: `CodecSimpleFrame{1, 2, 0x0304}` reads as before.
  Assigning a member (`frame.msgId = 1`) does not compile; make the value whole instead. A default-made value holds
  what it held, the declared flag values of a carrier among them.
- `encode` and `encode_to_vec` are unchanged in signature and in bytes. Both are written through
  `Wire::encode_source(src, sink)`, a template over any type that presents the codec's elements: a consumer's own type
  encodes without a copy into the generated one, by a member function of each element's name, or a function of that
  name in its own namespace taking it (`std::uint8_t msgId(const MyFrame&)`). `is_source<S>` says whether a type
  does; a type that does not fails to compile with a message naming the elements.
- `decode` is unchanged.
- A generated document that imports such a codec moves with it at regeneration: a validator's or procedure's
  expression reads `frame_.msgId()`, and a procedure's `<assign location="frame.msgId">` makes the value again,
  `frame_ = CodecSimpleFrame(msgId_, frame_.length(), frame_.payload())`. The document does not change. (The
  member is `this->v_frame` and the datum `v_msg_id` since ADR 0213, steps 6b and 6c.)

## A printed C++ codec holds a byte string to its bound as a type, and its derived length leaves the value (ADR 0081 step 4)

Landing: the commit that adds this section; every C++ tree is regenerated after it. It moves the positional codecs
that also hold byte strings of a stated bound, lengths derived from one byte string, variable-length integers, a
padded tail or a streamed write (47 codecs of the resources in all). The section above applies to each of them too.

- A byte string element is `::SCE::Forge::Bytes<MAX>` (`sce/forge/bounded.h`), a view of at most `MAX` bytes. Make
  one from your bytes with `Bytes<MAX>::make(bytes)`, which returns `std::nullopt` for a list past the bound, then
  make the value: `CodecLengthRef{1, *payload}`. A `std::vector` is not converted silently; the bound is checked
  once, where you make the view.
- The accessor returns the same view: `msg.payload().size()`, `msg.payload()[i]`, `msg.payload().data()`, a range
  `for`, and `==` against a vector. It views the value's own bytes; copy it out
  (`std::vector<std::uint8_t>(p.begin(), p.end())`) to keep it past the value.
- A length derived from a byte string is no longer an element: `msg.len` is gone, the constructor does not take it,
  and the encode writes the payload's own size. Drop it from your constructor calls and your sources.
- `encode_to_vec` returns `std::vector<std::uint8_t>`, no longer an optional: a value past its bound cannot be
  made, so the encode refuses nothing. Replace `if (auto bytes = msg.encode_to_vec()) use(*bytes);` with
  `use(msg.encode_to_vec());`. `encode` keeps its signature and returns only the sink's own failure.
- A source of the codec presents each byte string as anything that converts to `Bytes<MAX>` (a `Bytes<N>` with
  `N <= MAX`, or a `Bounded<std::vector<std::uint8_t>, N>`); a plain vector or a looser bound does not, and
  `is_source<S>` says so at compile time.
- `decode` is unchanged in signature and in what it refuses.

## A printed C++ codec presents a gated element as an optional value and derives its presence flag (ADR 0081 step 4)

Landing: the commit that adds this section; every C++ tree is regenerated after it. It moves the positional codecs
whose gated elements are each decided by one flag, and whose flags the encode derives: a presence flag, or a length
held in a flag (8 more codecs of the resources, 55 in all). The two sections above apply to each of them too.

- A gated element is `std::optional` of its type: `msg.seq()` returns `std::optional<std::uint16_t>`, and a gated
  byte string `std::optional<Bytes<MAX>>`. The constructor takes the same: `CodecPresentIfBasic{flags, std::nullopt}`
  or `CodecPresentIfBasic{flags, 7}`. A gated byte string is made by `Bytes<MAX>::make` where it is present.
- The flag that says an element is present is derived from the element. Its bit in the carrier you pass is ignored
  on encode, so `set_has_seq` before encoding is no longer needed and can no longer disagree with the element. A
  decoded value keeps the carrier as it was read, so its getters still answer what the wire said.
- A length held in a flag (`sce:length-field="carrier.flag"`) is derived from the bytes it measures in the same way;
  where a gate leaves the bytes out, the carrier keeps the bits you passed.
- `encode_to_vec` returns `std::vector<std::uint8_t>`, as for the codecs moved before. `decode` is unchanged.
- A source of the codec presents a gated element as anything that converts to the `std::optional` of its type.

## A printed C++ codec holds a text to its bound and to UTF-8 as a type (ADR 0081 step 4)

Landing: the commit that adds this section; every C++ tree is regenerated after it. It moves the positional codecs
whose texts state a bound (5 more codecs of the resources, 60 in all). The sections above apply to each of them too.

- A text element is `::SCE::Forge::Text<MAX>` (`sce/forge/bounded.h`), a view of at most `MAX` UTF-8 bytes. Make one
  with `Text<MAX>::make(text)` from a `std::string` or `std::string_view`; it returns `std::nullopt` for a text past
  the bound or one that is not well-formed UTF-8. A gated text is `std::optional<Text<MAX>>`.
- The accessor returns the view: `size()`, `data()`, `inner()` (a `std::string_view`), a range `for`, and `==`
  against a `std::string`. Copy it out (`std::string(t.inner())`) to keep it past the value.
- `is_valid_utf8` moved to `sce/forge/utf8.h`, which `sce/forge/codec.h` includes; code that includes `codec.h`
  sees no change.
- A generated algorithm that iterates a collection of a printed element reads its fields by accessor
  (`entry.pattern()`), and a collection indexed by a field of one finds by the accessor; both are regenerated.

## A printed C++ codec holds a body of another printed codec and derives its encoded length (ADR 0081 step 4)

Landing: the commit that adds this section; every C++ tree is regenerated after it. It moves the positional codecs
whose bodies are always there and are themselves printed (4 more codecs of the resources, 64 in all). The sections
above apply to each of them too.

- A body element is the value of its codec, presented by reference: `ext.ts()` returns
  `const CodecZenohTimestamp&`. The constructor takes the body's value: `CodecZenohTimestampExt{ts}`.
- A length that counts the bytes the body encodes to (`ext_size`) is no longer an element; the encode counts it.
- A source of the codec presents a body as any source of the body's codec, not only its generated value: a type of
  yours with the body codec's accessors is written as the generated value would be.
- `SCE::Forge::CountingSink` is a sink that counts what is written and keeps nothing.
- A printed codec that takes flag inputs keeps them as parameters of `encode`, `encode_to_vec` and `decode`, as
  before.

## A printed C++ codec's encode is not handed an input its value says (ADR 0081 step 4)

Landing: the commit that adds this section; every C++ tree is regenerated after it. It moves the codecs whose flag
inputs the value says by the field gated on them or by the body that forwards them (5 more codecs of the
resources, 69 in all, the wire expression and the declarations that hold it among them). The sections above apply.

- `encode`, `encode_to_vec` and `Wire::encode_source` of such a codec drop the input the value says:
  `wireexpr.encode_to_vec()` where it was `wireexpr.encode_to_vec(n)`. The value's suffix being present is what sets
  `N`. `decode` still takes the input, since the frame's carrier says it.
- `<Codec namespace>::input_<name>(value)` reads the input a value (or any source) says, as a `std::uint8_t`: use it
  where you set the parent's flag by hand, or drop that code where the parent is printed and derives it.
- A broadcast log over such an element reads the flag off the element on `publish` and stores it, so no entry is
  stored under a flag its bytes disagree with: `publish(publisher, element)` where it was
  `publish(publisher, element, flags)`. A log whose element also takes a flag its value does not say takes those as
  `{Log}GivenFlags`. The item a read returns still holds every flag in `{Log}Flags`. The fix was landed after the
  chain section below; the trees before it did not compile such a log.
- A flag the value says in some of its values only (ADR 0065 §6 R4e), whose `input_<name>(value)` answers a
  `std::optional<std::uint8_t>`, is given in `{Log}GivenFlags` as well: `publish` stores what the value says where
  it says it and the given bit where it says nothing, and hands the encode no such input. The fix was landed after
  this section; the logs before it did not compile.

## A printed C++ codec holds a list to its bound as a type and derives its count (ADR 0081 step 4)

Landing: the commit that adds this section; every C++ tree is regenerated after it. It moves the codecs whose lists
are always there, of a stated bound, of entries of a printed codec (6 more codecs of the resources, 75 in all). The
sections above apply.

- A list element is `::SCE::Forge::List<Entry, MAX>` (`sce/forge/bounded.h`), a view of at most `MAX` entry values.
  Make one with `List<Entry, MAX>::make(entries)` from a `std::vector<Entry>`; it returns `std::nullopt` past the
  bound. `repeat.frags.assign(n, e)` and `repeat.num_frags = n` become `CodecRepeatBasic{*List<Elem, 32>::make(v)}`.
- The count that states how many entries follow is no longer an element; the encode counts the list.
- `encode_to_vec` returns the bytes; a list past its bound cannot be made, so the encode refuses nothing.
- A source of the codec may present the list as any `Bounded<L, N>` with `N` at most `MAX`, of entries that are
  sources of the entry codec: a `Bounded<std::vector<MyEntry>, 8>` of your own type is written as is.

## A printed C++ variant codec derives its tag from the arm it holds (ADR 0081 step 4)

Landing: the commit that adds this section; every C++ tree is regenerated after it. It moves the variant codecs
whose tag a field or flag of their own holds and whose arms are printed (5 more codecs of the resources, 80 in all).
The sections above apply.

- The arm is `value.body()`, a `const {Codec}Variant&`, where it was the member `value.body`. The value is made by
  its constructor, the arm last: `CodecZenohExtEntry{header, CodecZenohExtEntryVariant{std::in_place_index<1>, zint}}`.
- The tag bits are derived from the arm: the header you pass need not name the arm, and its tag bits are ignored on
  encode. The catch-all `{Codec}Default{tag, body}` writes the tag it holds, masked to the tag's bits.
- A source presents its body as any `std::variant` whose alternative `i` is a source of arm `i`'s codec (the
  catch-all alternative has `tag` and `body` members), so your own arm types encode as the generated ones do.

## A printed C++ chain sets the flag its entries end on (ADR 0081 step 4)

Landing: the commit that adds this section; every C++ tree is regenerated after it. It moves the chains whose
entries are printed and end on a flag the chain sets (1 more codec of the resources, 81 in all).

- The end flag of each entry (`Z`) is set by the chain from where the entry stands, whatever the entry presents:
  set the entries' other bits and leave `Z` to the chain.
- A printed codec a parent may set a flag of has `<Codec namespace>::Overrides`, and its `Wire::encode_source`
  takes one last (empty by default). Pass one to set that flag yourself where you write the codec as an entry by hand.

## A printed C++ codec holds a body a gate decides as an optional value (ADR 0081 step 4)

Landing: the commit that adds this section; every C++ tree is regenerated after it. It moves the codecs whose
bodies a gate decides (5 more codecs of the resources, 86 in all, the three undeclarations among them).

- The body is `value.<element>()`, a `const std::optional<Body>&`, where it was the member `value.<element>`. The
  value is made by its constructor with `std::nullopt` or the body.
- The flag the body is gated on is derived from whether it is there: a parent that set it by hand drops that code.
  A printed undeclaration's `encode` no longer takes `Z`.
- A source presents the body as a `std::optional` of any source of the body's codec.
- A C++ decode of a codec whose last field is a length-ref, with no tail field, consumes the bytes it read and no
  more, as the Rust decode does. A caller that decoded such a codec from a cursor holding more bytes after it and
  relied on the cursor being consumed reads `cursor.remaining()` instead.

## A printed C++ codec holds a list a gate decides as an optional value (ADR 0081 step 4)

Landing: the commit that adds this section; every C++ tree is regenerated after it. It moves the codecs whose
lists a gate decides (2 more codecs of the resources, 88 in all).

- The list is `value.<element>()`, a `std::optional<::SCE::Forge::List<Entry, N>>` viewing the entries the value
  holds, where it was the member `value.<element>` of type `std::optional<std::vector<Entry>>`. The value is made
  by its constructor with `std::nullopt` or a list made by `List<Entry, N>::make(entries)`, which refuses more than
  `N` entries.
- The flag the list is gated on is derived from whether it is there: a parent that set it by hand drops that code.
- A source presents the list as a `std::optional` of any bounded list within the element's bounds whose entries are
  sources of the entry codec.

## A printed C++ codec holds a list or bytes of no stated bound to `kUnbounded` (ADR 0081 step 4)

Landing: the commit that adds this section; every C++ tree is regenerated after it. It moves the codecs whose lists,
byte strings or texts the protocol states no bound of (9 more codecs of the resources, 97 in all: the Zenoh
messages `err`, `msg_del`, `msg_put`, `oam`, `query`, `reply`, `response_final`, the extension envelope and the open
body among them).

- Such an element is `::SCE::Forge::List<Entry, ::SCE::Forge::kUnbounded>` (or `Bytes<kUnbounded>`,
  `Text<kUnbounded>`), where it was a public `std::vector` member. A list or bytes of any bound of the caller's own
  converts to it with no check.
- `SCE::Forge::kUnbounded` is the one "no bound" of the runtime; `SCE::Forge::ContentLine::kUnbounded` names it.
- A parent on the template's encode (a declaration, a transport envelope, a request, an interest body, a queryable
  declaration) holding one of the printed codecs that say an input of their own value refuses its encode with
  `PresentIfMismatch` where its own flag disagrees with what that value says, as the held codec refused it before
  it was printed. A caller that set the flag by hand sets it to agree, or reads the codec's `input_<name>(value)`.

## A printed C++ codec holds fields one gate decides together as one optional value (ADR 0081 step 4)

Landing: the commit that adds this section; every C++ tree is regenerated after it. It moves the codecs whose
gated fields one gate decides together, on one side (4 more codecs of the resources, 101 in all: the Zenoh
`decl_queryable`, `init_body`, `join` and the init body of the synthesis fixtures).

- The fields are `value.<gate>()`, a `const std::optional<{Codec}{Gate}>&` (`value.z()` holding `ext_type()` and
  `ext_value()` for a queryable declaration), where each was a member `std::optional<T>` of its own. The value is
  made by its constructor with `std::nullopt` or `{Codec}{Gate}{field, ...}`, so it cannot hold some of the fields
  and not the others.
- The gate is derived from whether the group is there: a flag of the codec is set by it, and an input the value says
  is read by `input_<gate>(value)`, which the encode is no longer handed.
- A source presents the group as a `std::optional` of any type that presents each field by name, by a member
  function or a free function of its namespace.

## A printed C++ codec derives a flag its arm or a gated body says (ADR 0081 step 4)

Landing: the commit that adds this section; every C++ tree is regenerated after it. It moves the codecs whose flag
is bound to an input the arm they hold says, or a body a gate decides says (5 more codecs of the resources, 106 in
all: the Zenoh declaration, declare and interest body, the transport envelope and the InitSyn envelope).

- The flag is derived from the arm the value holds, read through the arm's `input_<name>`, or from the gated body
  where the value holds it: the header you pass need not agree with it, and the encode no longer refuses a header
  that disagrees (`PresentIfMismatch`, which the template's encode of these parents returned).
- Where the value holds an arm that does not say the input (a declaration's `decl_final`, an undeclaration of a key
  expression), or no gated body, the flag is the bit the header you pass holds.

## A printed C++ codec derives the count of a list a gate decides (ADR 0081 step 4)

Landing: the commit that adds this section; every C++ tree is regenerated after it. It moves the codecs whose count
field is gated beside the list it counts (2 more codecs of the resources, 108 in all: the Zenoh hello and the
repeat-with-present-if fixture).

- The count is no longer an element of the value: `num_locators` (hello) and `num_elems`, which were members
  `std::optional<T>` of their own, are derived from the list where the value holds it, and written only there. A
  caller that set the count by hand drops that code.
- The list is `value.<element>()`, a `std::optional<::SCE::Forge::List<Entry, N>>`, as for any list a gate decides;
  the flag it is gated on is derived from whether it is there (hello's `L` is read by `input_l(value)`).

## A printed C++ codec holds fields on each side of a gate as a variant, and a list to its entries' law (ADR 0081 step 4)

Landing: the commit that adds this section; every C++ tree is regenerated after it. It moves the chain entries
whose fields lie on each side of a gate and every carrier of them (10 more codecs of the resources, 118 in all:
the chain entries `codec_chain_flag_entry` and `codec_chain_prev_entry`, and the chains and repeats that hold
them).

- Fields on each side of one gate are `value.<gate>()`, a `std::variant` of one class for each side, the side
  where the gate holds first (`CodecChainFlagEntryWideWide{long_value}`, `CodecChainFlagEntryWideNotWide{short_value}`),
  where each was a member `std::optional<T>` of its own. The gate is derived from the side the value holds and read
  by `input_<gate>(value)`; the encode is no longer handed it. A value made by default holds the side where no gate
  holds.
- A list whose entries say an input the list hands them is a `::SCE::Forge::Lawful<List<Entry, N, M>, Law>`
  (`sce/forge/law.h`), where it was a public `std::vector` member. It is made by `Lawful<...>::make(start, list)`,
  which refuses entries that say another value than their place asks: the start is the flag the parent binds to
  every entry (`head.W`), a `std::tuple` of one start for each input where the entries say several, and
  `::SCE::Forge::FixedStart{}` for an input a chain supplies from the entry before. The parent's flag is derived
  from the start, so a caller that set it by hand drops that code.
- The input a list a gate decides says (`codec_chain_flag_forward`'s `wide`) is read by `input_<name>(value)` as a
  `std::optional<std::uint8_t>`, empty where the list is absent, and the encode is no longer handed it.

## A printed C++ codec holds an enum field as the enum's type, and refuses an undeclared value on the cursor (ADR 0081 step 4)

Landing: the commit that adds this section; every C++ tree is regenerated after it. It moves the codecs whose
fields are typed by an imported enum (2 more codecs of the resources, 120 in all: `codec_enum_fields` and
`codec_enum_gated`).

- An enum field is `value.<element>()`, of the enum's type (`std::optional` of it where a gate decides it), where
  it was a public member. The value is made by its constructor, and the encode writes the enum's carrier.
- A value made by default holds the first variant the enum's document declares, not the carrier's zero, which a
  closed set may not declare.
- Every C++ codec, printed or not: a closed enum's decode of a carrier value no variant declares returns
  `std::nullopt` with `cursor.last_refusal()` holding `::SCE::Forge::CodecError::UndeclaredEnumValue`. Before, the
  cursor recorded nothing, so the refusal read as running out of bytes; a stream reader that waited for more bytes
  on such a frame now drops it.

## A printed C++ codec holds a byte string on one side of a gate as the arm that holds it (ADR 0081 step 4)

Landing: the commit that adds this section; every C++ tree is regenerated after it. It moves the codecs whose
gated byte string is counted by a length always on the wire (2 more codecs of the resources, 122 in all:
`codec_present_if_length_ref` and `codec_ext_encoding_info`).

- The bytes and their length are `value.<gate>()`, a `std::variant` of the side that holds the bytes
  (`...FlagsHasPayloadHasPayload{payload}`) and the side that states the length alone
  (`...FlagsHasPayloadNotHasPayload{payload_size}`), where each was a public member. The flag and, on the side
  with bytes, the length are derived; a caller that set them by hand drops that code.
- A consumer type that presents such a group to `Wire::encode_source` presents the bytes of an arm as a reference
  or a view (`Bytes<N>`, a `const Bounded<...>&`), not as a list that owns them returned by value, which the
  source trait refuses (`::SCE::Forge::Detail::Lasting`).

## A printed C++ codec holds a list or a body on one side of a gate as the arm that holds it (ADR 0081 step 4)

Landing: the commit that adds this section; every C++ tree is regenerated after it. It moves the codec whose
list of entries is one arm of a gate (1 more codec of the resources, 123 in all: `codec_zenoh_value_zbuf`).

- The arm's list is `arm.<list>()`, a `List<Entry, N>` view of the entries the arm holds, and a body is
  `arm.<body>()`, a `const Body&`; the arm's constructor takes the view or the body, and the count of the list is
  derived where it was a public member.
- A consumer type that presents such a group to `Wire::encode_source` presents the list of an arm as any list
  within its bound whose entries are sources of the entry codec, and a body as any source of the body's codec,
  as a reference or by value: the encode keeps what the read returns, by address or whole
  (`::SCE::Forge::Detail::Kept`), until it writes it. A list or a body that more than one arm holds is not
  printed yet.

## A printed C++ codec derives the flags of a disjunction from the arm it holds (ADR 0081 step 4)

Landing: the commit that adds this section; every C++ tree is regenerated after it. It moves the codecs whose
fields a gate `a || b` decides (2 more codecs of the resources, 125 in all: `codec_present_if_disjunction` and
`codec_zenoh_interest`).

- The fields such a gate decides are `value.<gate>()`, a `std::optional` of a `std::variant` with an arm for each
  way the flags hold the gate (`...WantsA`, `...WantsB`, `...WantsAWantsB`), where they were public members, and
  the flags are derived from the arm: a caller that set them by hand drops that code, and the carrier's other bits
  stay what the value presents.
- A consumer type that presents such a group to `Wire::encode_source` presents a body or a list that several arms
  hold as one type in all of them (the trait `is_<member>_read_alike`), as the Rust group holds it as one type
  parameter. The previous section's exception for a list or a body more than one arm holds no longer applies.

## A printed C++ codec reads a flag input off the arm of its variant that says it (ADR 0081 step 4)

Landing: the commit that adds this section; every C++ tree is regenerated after it. It moves the codec whose
variant has an arm that says a flag input the codec takes, and the chain of its entries (2 more codecs of the
resources, 127 in all: `codec_zenoh_value_entry` and `codec_zenoh_query_value`).

- The value is the class with its header and its body, a `std::variant` of each arm's value in turn, the
  catch-all last, as for any printed variant. `encode` and `encode_to_vec` no longer take the input the arm says,
  which they checked against the arm: a caller drops the argument.
- `input_<name>(src)` answers what the arm the source holds says: a `std::optional<std::uint8_t>`, empty while
  the source holds an arm that does not read the input. A parent that hands the decode the input derives it from
  here for the encode.
- A chain of such entries is `value.<chain>()`, a `Lawful` list held to the law its entries say the input by,
  where it was a public `std::vector`: a caller makes the list with `make`, which refuses entries that say the
  input otherwise than the entry before them gives it, and an entry whose arm does not read the input follows
  any entry.

## A printed C++ codec writes a variant whose arm's own header holds its tag (ADR 0081 step 4)

Landing: the commit that adds this section; every C++ tree is regenerated after it. It moves the codecs whose
variant reads its tag from a peek byte the arm reads again as its own header, and the envelope of two of them
(5 more codecs of the resources, 132 in all: `codec_variant_default_marker`, `codec_variant_peek_basic`,
`codec_zenoh_request`, `codec_zenoh_response` and `codec_zenoh_network_envelope`).

- The value is the class made of its fields and its `body`, a `std::variant` of each arm's value in turn, the
  catch-all last, where `body` was a public member; a caller reads `value.body()` and makes the value with its
  constructor.
- The tag is the arm's own: the arm's header holds it, an arm made by default holding the value its codec
  declares, so a consumer type presents the arm alone, as a source of the arm's codec, and the encode writes it.

## A printed C++ codec derives the flag that dispatches the variant of a body it embeds (ADR 0081 step 4)

Landing: the commit that adds this section; every C++ tree is regenerated after it. It moves the codec whose
flag the import declares as the dispatch of the embedded variant (1 more codec of the resources, 133 in all:
`codec_embed_variant_dispatch`).

- The value is the class with its carrier and its body, where they were public members, and the flag is derived
  from the arm the body holds: a caller that set it by hand drops that code, and the carrier's other bits stay
  what the value presents.

## A printed C++ codec holds a physical quantity behind its unit accessors (ADR 0081 step 4)

Landing: the commit that adds this section; every C++ tree is regenerated after it. It moves the codec whose
field declares `sce:quantity` (1 more codec of the resources, 134 in all: `codec_quantity_temperature`).

- The value is the class with the raw field behind its accessor, where it was a public member: read it as
  `raw_temp()` and set it in its unit with `set_raw_temp_phys(...)`; `raw_temp_phys()` reads it in its unit as
  before. The wire is unchanged.
- The unit getter converts with `static_cast<double>` where it used a C-style cast; the value it returns is the
  same.

## A printed C++ codec holds two lists of one count as one `Aligned` (ADR 0081 step 4)

Landing: the commit that adds this section; every C++ tree is regenerated after it. It moves the codec whose
two lists share one count and one of them a gate decides (1 more codec of the resources, 135 in all:
`codec_repeat_unconditional_count`).

- The value is the class with the group of the gate behind its accessor, a `std::variant` of a class per arm,
  where it held the count and each list as public members. The arm that holds both lists holds them as one
  member named after the two (`links_weights()`), a `SCE::Forge::Aligned` of two lists, made by
  `Aligned<...>::make(first, second)`, which is empty where their counts differ; the arm that holds the first
  alone holds it as a list.
- The count and the flag `H` are derived from the arm the value holds and the lists it holds: drop the code that
  set them. The carrier's other bits stay what the value presents.
- The encode no longer refuses the value: a value cannot hold two lists of different counts, so `encode`
  reports only what the sink refuses, and `encode_to_vec` returns the bytes where it returned a `std::optional`
  of them.
- `SCE::Forge::Aligned` (`sce/forge/bounded.h`) presents `first()`, `second()` and `size()`; two of them
  convert as their lists do and compare equal where both lists do.

## A printed C++ codec holds a chain in the arm of the gates on its entries (ADR 0081 step 4)

Landing: the commit that adds this section; every C++ tree is regenerated after it. It moves the codec whose
fields the kinds of entry its chain holds decide, with a flag of its own (1 more codec of the resources, 136
in all: `codec_chain_has_tagged`).

- The value is the class with the group of the gates behind its accessor, a `std::variant` of a class per
  assignment of the gates, where it held the chain and each gated field as public members. Each arm holds the
  chain as a `SCE::Forge::Chain` of the kinds it says the chain holds an entry of and none of, made by
  `make(list)`, which is empty where the list is not such a chain; the fields the gates leave in are the
  arm's.
- The flag joined with the memberships (`header.wide`) is derived from the arm the value holds: drop the
  code that set it. The carrier's other bits stay what the value presents.
- `sce/forge/membership.h`, included by `sce/forge/codec.h`, holds `Chain`, `Kinds` and `Placed`; a kind is
  the codec's `<Codec><Chain>Has0x<id>Key`, whose `matches(entry)` reads the entry's identifier.

## A printed C++ codec holds a chain its own gate leaves out optionally in the arm of no kind (ADR 0081 step 4)

Landing: the commit that adds this section; every C++ tree is regenerated after it. It moves the codec whose
fields the kinds of entry a gated chain holds decide (1 more codec of the resources, 137 in all:
`codec_chain_has_envelope`).

- The arm where the chain holds none of the kinds holds it as a `std::optional` of its `Chain`: an absent
  chain holds no entry of any kind either. The chain's presence flag (`header.E`) is derived from whether
  the arm holds it: drop the code that set it.
- A count or a length gated on a membership (`payload_len`, `slice_count`) is derived from what the arm
  holds and written where the arm the value holds says the chain has the kind.

## A printed C++ codec holds a bare entry as its place among the others (ADR 0081 step 4)

Landing: the commit that adds this section; every C++ tree is regenerated after it. It moves the codec whose
fields a bare marker entry of its chain decides (1 more codec of the resources, 138 in all:
`codec_chain_has_marker`).

- The arm where the marker's gate holds holds the chain as a `SCE::Forge::Placed` of the other entries and
  the marker's place among them, made by `make(rest, place)`; a value made by default is the marker alone.
  Drop the marker entry from the list the value held: the encode writes it where the place says, as
  `<Codec><Chain>Has0x<id>Key::named()`, with its continuation flag as the walk sets it.
- The arm where the gate does not hold holds the chain as in the section above, of no entry of the kind.

## A printed C++ CBOR map is made by its constructor and read by its accessors (ADR 0081 step 4)

Landing: the commit that adds this section; every C++ tree is regenerated after it. It moves the CBOR map of
the resources (1 more codec, 139 in all: `codec_cbor_map`) and every CBOR map whose enums have unsigned
carriers, the standard mesh envelope among them.

- The map is a class with its entries behind accessors, made by a constructor that takes each in declaration
  order, where it held them as public members. A text is a `SCE::Forge::Text<Max>` and a byte string a
  `SCE::Forge::Bytes<Max>` (`Bytes<N, N>` for one of exact length), made by `make`, which is empty past the
  bound; an entry the map may lack is a `std::optional` of its type.
- `encode_to_vec` returns the bytes, not an optional: a value within its bounds has a frame. A value past a
  bound is refused where it is made. `Wire::encode_source` encodes any type that presents the entries.
- `SCE::Forge::Cbor::write_text` and `write_bytes` take a `std::string_view` and a `Span<const std::uint8_t>`;
  a `std::string` and a `std::vector` still convert.

## A printed C++ content-line codec is made by its constructor and read by its accessors (ADR 0081 step 4)

Landing: the commit that adds this section; every C++ tree is regenerated after it. It moves every content-line
codec (5 more of the resources, 144 in all: `codec_content_line_enums`, `codec_content_line_event`,
`codec_content_line_open`, `codec_content_line_records`, `codec_content_line_required_lists`).

- The component is a class with its entries behind accessors, made by a constructor that takes each in the
  order the codec presents them (each property, then its parameters), where it held them as public members. A
  text is read as a `std::string_view`, a repeated property or a list of values as a `SCE::Forge::Span` of
  what the value holds, and an entry that may be absent as a `std::optional`; the constructor takes the same
  types, so a `std::string`, a `std::vector` and a `std::optional<std::string>` convert.
- A line record (`{Codec}{Property}Line`) is a class made the same way: its parameters, then its `value` or
  its `values`.
- `encode` still returns the refusal and `encode_to_vec` still returns `std::nullopt` for a value the lines
  cannot carry; nothing of a refused value reaches the sink. `Wire::encode_source` encodes any type that
  presents the entries, a repeated property as any range and a line record as any type that presents its
  elements (`is_{property}_line_source`).
- `SCE::Forge::ContentLine::Writer` takes views: `param` and `string` a `std::string_view`, `strings` any range
  of elements that convert to one. A braced list no longer deduces a range; name its type.

## A C++ codec is printed from its plan or refused by name (ADR 0081 step 4)

Landing: the commits that add this section; every committed tree whose template hash covers the C++ codec
templates is regenerated after it. No codec of the repository changes: each was printed already.

- The C++ backend has no other encode of a codec: a codec whose plan uses a form the printer does not lower is
  refused at generation with `generate/unsupported-feature`, `codec '<name>': <form>`, and nothing is written for
  it. The forms are a `float32`, `float64` or `bool` field, which no C++ value has a type for yet, a list on one
  side of a gate held to the law its entries say their inputs by, and a chain of slots whose entries are held to
  an input. Generate such a codec for another backend, or declare the field as an integer of the width the wire
  carries.
- A codec that embeds, lists or holds as an arm a codec the C++ backend refuses is refused for it, at the field or
  the arm that holds it, with that codec's clause; a validator, a procedure or another document that imports such a
  codec is refused for it too, naming the alias it imports the codec under.
- A C++ CBOR map's struct is the printed class, as it already was for every map: nothing changes for a consumer.

## A printed C++ codec holds a list held to its law in the arm of a gate (ADR 0081 step 4)

Landing: the commits that add this section. No codec of the repository changes: none used the form, which the
section above names among the refused ones (`codec_repeat_flag_group` of the resources is the one that does now).

- A list on one side of a gate whose entries say the input it hands them is printed: the arm that holds it holds
  it as a `SCE::Forge::Lawful` of the list's law, as the value holds such a list alone, made by
  `make(start, list)`, which is empty where an entry says other than its place asks. The flag bound to every
  entry is derived from the start where the value holds that arm, and is the bit the value presents where it
  holds another: drop the code that set it.
- Two forms of it stay refused, each by a clause of its own: a list whose law is over an input of the codec's own
  (`a list on one side of a gate, held to the law its entries say the codec's own input <name> by`), and a list
  held to a law that shares its count with another list a gate decides.

## A list in the arm of a gate says the codec's own input it hands its entries (ADR 0081 step 4)

Landing: the commits that add this section. No codec of the repository changes: none used the form
(`codec_repeat_flag_forward_group` of the resources is the one that does now).

- Rust: a codec whose own flag input is bound to every entry of a list one side of a gate holds says the input by
  the list's start (docs/adr/0065 §6 R4b, R8). `{Codec}::input_{i}(src)` read that start through an accessor of
  the list's own, which the source trait has not for a member of a group, so such a codec did not compile. It now
  reads the start off the group's accessor: `Some` where the value holds the arm that holds the list, `None` in
  any other arm. A source changes nothing.
- C++: such a codec is printed; it was refused by the clause `a list on one side of a gate, held to the law its
  entries say the codec's own input <name> by`, which is gone. `input_<name>(src)` answers a
  `std::optional<std::uint8_t>`, read off the group the source presents, which it reads once; the encode takes no
  argument for the input.

## A list held to its law shares its count with a list always there (ADR 0081 step 4)

Landing: the commits that add this section. No codec of the repository changes: none used the form
(`codec_repeat_flag_aligned_group` of the resources is the one that does now).

- A list a gate decides whose entries say the flag it hands them, and that shares its count with a list always
  there (docs/adr/0065 §6 R5, R8), is held by the arm that holds both as one `Aligned` of the two, its second list
  a `Lawful` of the list's law. Rust: `Lawful` now counts as the list it holds (`Counted`), so `Aligned::new`
  takes it, and the eager decode reads the two lists into locals and pairs them by value, since the pair's
  in-place door gives the second list default entries that need not follow its law. C++: such a codec is printed;
  it was refused by the clause `a list held to the law its entries say their inputs by, sharing its count with
  another list a gate decides`. The bound flag is derived from the second list's start where the value holds the
  arm that holds both, and is the bit the value presents where it holds the other arm: drop the code that set it.
- The list always there of such two, held to a law itself, stays refused by C++ by name (`a list always there held
  to the law its entries say their inputs by, sharing its count with a list a gate decides`); no codec uses it.

## A list always there held to its law shares its count with a list a gate decides (ADR 0081 step 4)

Landing: the commits that add this section. No codec of the repository changes: none used the form
(`codec_repeat_flag_aligned_always` of the resources is the one that does now).

- A list always there whose entries say the flag it hands them, and that shares its count with a list a gate
  decides (docs/adr/0065 §6 R5, R8), is a `Lawful` of the list's law in every arm of the gate's group: the first
  list of the `Aligned` the arm where the gate holds holds, and alone in the other. The bound flag is derived from
  its start whichever arm the value holds: drop the code that set it. C++: such a codec is printed; it was refused
  by the clause `a list always there held to the law its entries say their inputs by, sharing its count with a list
  a gate decides`. Rust: such a codec did not compile, and now does. The encode read the list's start as if the
  group bound it alone, where the group binds it off the arm the value holds as an `Option`, and the eager decode
  declared the list unassigned before filling it from its start (`refill_from`); it now starts from the list's
  default, as a list filled by `refill` does.

## A payload schema states its keys in the order the document declares them (ADR 0087 §1.1)

Landing: the commit that adds this section; every tree holding a `JSON_SCHEMA` constant or a GBNF table (the Rust,
Kotlin, Go and Swift static_datamodel units, and the Rust and Kotlin mesh units) is regenerated after it.

- A schema's `properties` and `required`, and a GBNF record's keys, follow the order the event-schema document
  declares its fields, at every depth; they were sorted by name. The schema's keywords stand in one fixed order
  (ADR 0087 §1.1 item 4). The set of payloads a schema admits, its `$id` and its `x-sce-source-hash` are unchanged.
- A grammar-constrained decoder that reads the schema (llguidance, XGrammar, Outlines) writes an object's keys in the
  schema's order, so its output now follows the declared order. Declare a record's fields in the order a writer
  should produce them; nothing else needs to change.
- A consumer that holds the constant's text, or a digest of it, as a fixture sees new bytes of the same length;
  replace the fixture. A consumer that parses the schema sees the same schema.

## A Kotlin Mesh peer names its causal group, and the router answers a causal offer (ADR 0085 §3.2)

Landing: a6528e08ae (the Kotlin core's causal route) and e80bd67293 (the rule as standard Mesh algorithms, which
regenerates every Mesh tree from `stdlib/mesh`).

- `PeerConfig` gains `causal: CausalGroup?` with no default. A host that builds a `PeerConfig` by hand passes
  `causal = null` for a binding without `delivery: causal`; the generated `MeshPeers.kt` already does. A causal
  binding's group is `CausalGroup(name, epoch, view)` as `deploy.yaml`'s `group:` states it.
- `Effect` gains `Accepted(peer, dot)`, `Refused(peer, refusal)` and `AnnounceDue(peer)`, and `RouterError` gains
  `NotCausal(peer)` and `CausalNotStarted(peer)`. A `when` over either sealed class that has no `else` stops
  compiling: add the arms. A host with no causal binding never receives them, and handling them as no-ops is correct
  there.
- A causal peer is started with `Router.startCausal(peer, start, room, announceEveryMs)` before its first send, told
  each commit with `Router.committed(peer, dot, nowMs)` once its journal holds it, and asked to announce with
  `Router.announce(peer, id, nowMs)` when `AnnounceDue` comes. Nothing changes for a peer whose `causal` is `null`.
- The Rust Mesh units `envelope_id` and `ordering_slot` keep their schemas; only the `x-sce-source-hash` inside
  their `JSON_SCHEMA` text moves with the regenerated standard library. A consumer that holds that text or its
  digest as a fixture replaces it; a consumer that parses the schema sees the same schema.

## A C++ machine holds a list, a text and a byte string in types that hold their bounds (ADR 0086 §7.4)

Landing: the commits that add this section and the forge runtime's owned forms (`sce/forge/bounded.h`); the C++
trees are generated where they are built, and every committed tree whose template hash covers the C++ templates is
regenerated after it.

- The forge runtime names the owned forms of `Bounded<L, Max, Min>`: `SCE::Forge::OwnedText<N>`
  (`Bounded<std::string, N>`), `SCE::Forge::OwnedBytes<N>` (`Bounded<std::vector<std::uint8_t>, N>`) and
  `SCE::Forge::OwnedList<T, N>` (`Bounded<std::vector<T>, N>`). Each is made by `make(list)`, which answers
  `std::nullopt` past the bound (and for a text that is not UTF-8), by `literal("…")` or `literal({…})`, whose length
  a `static_assert` judges against the bound, or by a widening from a tighter bound. A list grows by `push(value)`,
  which answers `false` once it holds `N` and leaves it as it was, and is emptied by `clear()`. Nothing throws, and
  no element is reached mutably.
- A generated `sce-static` machine holds a `list<T>[N]` variable in `OwnedList<T, N>`, a `string[N]` variable in
  `OwnedText<N>` and a `bytes[N]` variable in `OwnedBytes<N>`, an optional one in `std::optional` of the same; a
  record the machine declares holds its `string[N]` and `bytes[N]` fields the same way, and a composed payload
  (a payload whose schema holds a list, a record or an optional over either) holds every text, byte string and
  list at any depth so. A reader a host calls is unchanged: it lends the plain value (`const std::string &`,
  `const std::vector<uint8_t> &`, `const std::vector<T> &`). A record a host reads compares its text with a
  `const char *`, a `std::string` and a text of any bound, and lends it wherever a `const std::string &` or a
  `std::string_view` is taken.
- A composed payload's `raise<Event>` takes each field in its bounded type and, where no list of the payload states a
  lower count, returns `void` and refuses nothing: a value past a bound is no value of its type, so build it through
  `make` and handle its `std::nullopt` where you make it. A payload whose list states a lower count still answers
  the refusal of a list short of it, as before.
- An event schema's unit holds a `string[N]` field in `OwnedText<N>` and every composition in the owned forms
  (`OwnedList<T, N>`, `OwnedBytes<N>`); an entry `bytes[N]` field stays `std::vector<uint8_t>`. A host that wrote
  `payload.title = "beta"` writes `payload.title = decltype(payload.title)::literal("beta")`, or `make` of a text
  built at run time. A test template's unit takes a `string[N]` parameter as `const OwnedText<N> &`.
- A printed C++ CBOR map whose list's records hold a text is printed from its plan now, as one whose records hold
  only booleans and unsigned integers is: its encode refuses nothing.
- An entry event's payload struct and a host-run invocation's request and result records are unchanged: they keep
  `std::string` and `std::vector<uint8_t>`, as on Rust, until ADR 0086 section 4.4 lands on every lane.
- `SCE::Forge::Checked::bounded` is gone: no generated code calls it. Write
  `SCE::Forge::Checked::held<OwnedText<N>>(failure, value)` (or `held<OwnedBytes<N>>`), or
  `SCE::Forge::Checked::heldList<N>(failure, list)`, which record `CapacityExceeded` and answer the empty value past
  the bound, as `bounded` did, and never cut the value.
- `SCE::Forge::otherwise` over an `OwnedText<N>` or `OwnedBytes<N>` answers the plain `std::string` or
  `std::vector<uint8_t>`, so a default of another bound or a literal is read as the text it is.
- An id a `<send idlocation>` or an `<invoke idlocation>` writes into a string variable is held to that variable's
  bound as any text written to it is: one past it is refused whole, raises `error.execution`, and the send sends
  nothing or the invocation does not start.

## The standard date expression is a union, and `resolve_date` takes it (ADR 0092 step 6)

Landing: the commit that adds this section; every committed generated tree whose source hash reads the standard
library is regenerated after it, the Swift static_datamodel tree's `DateExpression.swift` and `ResolveDate.swift`
among them.

- `sce:std/time/date_expression.scxml` is a union over `DateKind` (ADR 0092 section 10), no longer a record of
  `kind` and five optional numbers. The generated `DateExpression` is each backend's sum (ADR 0092 section 7): a
  Rust and a Swift `enum`, a Kotlin `sealed interface`, a C++ struct of one `std::variant`, a Go value struct, a
  Python class every case's dataclass derives from, a C11 struct of the tag and a `union`. Build a value by its
  case's constructor around the case's record, `DateExpression::Absolute(CivilDatePayload { year, month, day })` on
  Rust, `DateExpression.none` for the case that holds nothing; read the kind by the unit's tag member (`kind()`,
  `kind`, `Kind()`, `.tag` on C11) and a case's numbers by its proven read where the kind is known.
- Five records hold the cases' numbers beside `civil_date`: `month_day` (`month`, `day`), `date_shift` (`count`),
  `date_weekday` (`weekday`), `week_weekday` (`weekday`, `count`) and `month_offset_day` (`day`, `count`), every
  field present. A host that built the flat record builds the case of its kind instead; a number another kind
  reads has no place in it.
- `resolve_date(today, kind, year, month, day, weekday, count)` is `resolve_date(today, expression)`, and no longer
  fails `precondition` for a number its kind reads being absent: the type holds it. Every other failure is the one
  it was. A statechart hands it the union variable it lifted the answer into.
- The schema id moves from `urn:sce:schema:date_expression:1` to `urn:sce:schema:date_expression:2`, the revision of
  `DateKind`, and `JSON_SCHEMA` is a `oneOf` of one object per kind. Stored texts need nothing: a flat text whose
  kind's numbers are present reads as the union's value of that kind, the `null`s under the other keys stepped
  over; a flat text that lacked a number its kind reads, which the resolver refused, is now refused by the lift as
  `missing`, with its pointer.

## An origin profile's container builds itself from the origin, field by field (ADR 0077 §7, amendment of 2026-11-15)

Landing: the commit that adds this section. It touches only a consumer that implements `OriginStorage` and
generates with `--owned-origin`; every codec generated with the option is regenerated, and nothing else changes.

- `OriginStorage` keeps `type Origin` and loses `bytes_from` and `str_from`. Move each body to the container it
  builds: `impl FromOrigin<MyOrigin> for MyBytes { fn from_origin(origin: &MyOrigin, view: &[u8]) -> Result<Self,
  CodecError> { .. } }` for a byte container, `FromOriginStr<MyOrigin>` with `from_origin_str(origin, view: &str)`
  for a text one. A body that matched on whether `view` lies inside the origin stays as it was, in the container
  whose memory it shares.
- A container that copies says so with the runtime's helper, `copy_from_origin(origin, view)` or
  `copy_str_from_origin(origin, view)`. There is no impl for every `SceByteBuf`: a container with no `FromOrigin`
  for the profile's origin is a compile error at the projection, which names it. To give a runtime container one
  (`GrowBytes`, `GrowStr`) the origin type has to be the consumer's own, for the orphan rule; a profile whose
  `Origin` is a foreign type (`Arc<Vec<u8>>`) wraps it in a struct of its own.
- `{Codec}::try_into_owned_in_origin` asks `S: {Codec}Origin`, where it asked `S: {Codec}Storage + OriginStorage`.
  The trait is generated beside the projection and names `OriginBytes<Tag>` or `OriginStr<Tag>` for each byte
  string and text of the codec, and each held codec's `{Inner}Origin`. A site generic over the profile names that
  trait. `OriginBytes` and `OriginStr` hold for every profile whose container for the tag has the constructor; a
  profile does not implement them.
- The profile may now hold each byte field in the container it chooses by tag. Where it answered
  `impl<Tag> HoldsBytes<Tag> for MyProfile` with one container, it can name the tags instead, from a list in a
  macro, so that a frame-sized payload is shared and a short field beside it is copied; a tag the list leaves out
  is a compile error at the projection that reaches it.

## A narrow VLE reads a ZInt64 and bounds its value (RFC Appendix B)

Landing: the commit that adds this section.

- A `sce:bit-size="vle"` field of type `uint16` or `uint32` is a ZInt64 on the wire, as in `zenoh` and
  `zenoh-pico`: the type bounds the value, not the encoding. Every runtime's reader (`read_vle_u16`,
  `read_vle_u32`, `readVle`, `ReadVLEU16`, `sce_forge_cursor_read_vle_u16` and their siblings) reads one ZInt of 1
  to 9 bytes at every width and then refuses a value past the width with the width-overflow error it refused with
  before.
- A decode now accepts a padded encoding of a value its type holds: `81 80 80 00` reads as 1 in a `uint16` field,
  where it was refused for its fourth byte. A frame that was refused for the length of a narrow VLE alone now
  decodes, and its cursor moves past the whole ZInt. A value past the width (`80 80 04`, 65536, in a `uint16`) is
  refused as before, and a chain the buffer ends inside still needs more bytes.
- An encode is unchanged: it writes the minimal encoding, at most 3 bytes for a `uint16`, 5 for a `uint32` and 9 for
  a `uint64`, so `MAX_ENCODED_BYTES` and every encode buffer keep their size. A receive buffer sized from
  `MAX_ENCODED_BYTES` holds every frame this encoder writes, and a peer that pads a narrow VLE can send a frame up to
  6 bytes longer per `uint16` field and 4 per `uint32`; size a receive buffer from your transport's frame size.
- The Swift `appendVle` over an 8-bit type writes a value of 128 or more as a two-byte ZInt; no codec field has that
  type, and a 16-, 32- or 64-bit value is written as before.
- A link's `<sce:rx-pool>` slot is held to the largest frame a decode accepts, each VLE of the framer counted at 9
  bytes, and its `<sce:tx-pool>` slot to the largest frame the encode writes, as before.
  `link/pool-slot-smaller-than-framer-max` now refuses an rx slot that held only the encoded frame of a framer with a
  `uint16` or `uint32` VLE (6 and 4 bytes more each; a `uint64` VLE counts 9 on both sides); raise its
  `<sce:slot-size>` to the figure the message names. The message says "worst-case frame size" where it said "worst-case encoded
  size"; its code and id are unchanged. `ImportContext::codec_max_received_bytes` holds the received figure beside
  `codec_max_bytes`, and `CodecModel::max_frame_bytes_as` and `frame_bytes_with_as` count either side
  (`FrameBound::Written`, `FrameBound::Received`).

## Swift writes every codec the other backends write (docs/adr/0072 amendment of 2026-11-16)

Landing: the commits that add this section.

- A Swift codec whose field is typed by an imported enum, whose variant has an arm under a build feature, whose
  word is in the native byte order, or whose frame read field by field has a field of fewer whole bytes than its type,
  was refused by name (`generate/unsupported-feature`, "has no Swift lowering yet") and is now generated. A consumer
  that left such a codec out of its Swift tree adds it.
- `CodecError` of `SceForgeRuntime` gains `undeclaredEnumValue`, thrown by a decode of a field of a closed enum that
  holds a number no variant declares, and `variantArmNotBuilt`, thrown by a decode of an arm's tag in a build that
  leaves the arm out. A `switch` over `CodecError` with no `default` adds the two cases.
- An arm under the feature `<name>` is built unless the build sets the condition `SCE_FEATURE_<NAME>_OFF` (upper
  case, `-` read as `_`): `-D SCE_FEATURE_<NAME>_OFF`, or `.define("SCE_FEATURE_<NAME>_OFF")` in the target's
  `swiftSettings`. A build that sets none keeps every arm, as before.

## A printed Python codec derives its byte strings' lengths, and holds each byte string in the class of its bound (ADR 0081 step 4)

Landing: the commit that adds this section; every Python tree is regenerated after it. It moves the positional
codecs whose elements are integers, flag sets, enums and byte strings, each always there, whose every derived
element is the length of one byte string held in a field of its own, and whose encode refuses nothing (the
codecs `sce_build::python_codec_printed_file` answers `Some(true)` for). Every other Python codec is unchanged.

- A length the encode derives is no longer a field of the value: `msg.len` is gone, the dataclass does not take
  `len=`, and `decode` gives none back. The encode writes the length of the bytes it writes, less or more what
  `sce:length-arith` says. Drop the length from your constructor calls; read `len(msg.payload)` where you read it.
- A byte string element is a value of a class the module names, `{Codec}{Element}Bytes` (for example
  `CodecLengthRefPayloadBytes`), a subclass of `sce_forge_runtime.bounded.BoundedBytes` and so of `bytes`. It is
  made only within the element's bound and raises `LengthOutOfRange` past it. The value makes it of whatever bytes
  you hand it, where the value is made and wherever you set the element after, so
  `CodecLengthRef(msg_id=1, payload=b"abc")` and `msg.payload = b"abc"` still read as before, and raise
  `LengthOutOfRange` there, not at `encode`, for bytes past the bound. Everything a `bytes` does, the element does.
- `encode` no longer raises for a byte string past its bound, as no value holds one. `encode_to_bytes` and
  `encode` keep their signatures.
- `encode_source(src, w)` of the codec's module encodes any object that presents the codec's elements as attributes, which
  `{Codec}Source`, a `typing.Protocol`, names: the dataclass is one, and so is any object of yours with those
  attributes. A byte string of such a source is a value of the element's class.

## A printed Python codec holds text to its bound and derives the flag of a gated element (ADR 0081 step 4)

Landing: the commit that adds this section; every Python tree is regenerated after it. The printed set grows by the
codecs that also hold a text, an element a flag of the codec's own gates, or a length gated beside its content.

- A text element is a value of `{Codec}{Element}Text`, a subclass of `sce_forge_runtime.bounded.BoundedText` and so
  of `str`, held to its bound in UTF-8 bytes. The value makes it of whatever `str` you hand it and raises
  `LengthOutOfRange` past the bound, or `InvalidUtf8` for a text no UTF-8 holds (a lone surrogate). A length
  derived from a text is gone from the value, as one derived from a byte string is.
- An element a gate decides is `None` where it is absent, as before. The flag that gates it is now derived: the
  encode sets it exactly where the element is there and clears it where it is not, whatever bit the carrier you
  hand it holds. Stop setting the flag before you encode; a value whose flag disagreed with its element, which the
  encode refused or wrote as it stood, is now written as the element says.

## A printed Python codec derives the encoded length of a body it holds (ADR 0081 step 4)

Landing: the commit that adds this section; every Python tree is regenerated after it. The printed set grows by the
codecs that hold a body of a codec Python prints, which is handed no flag input.

- A field that holds the encoded length of a body (`sce:length-from`) is gone from the value: the encode writes the
  length of the frame it writes for the body. Drop it from your constructor calls.
- A body element defaults to its codec's own default value, made by its class, where it defaulted to `b""`.
- `encode_source` writes a body through `encode_source` of the body's codec's module, so a source of the parent
  presents the body as any source of the body's codec (`{Body}Source`).

## A printed Python codec holds a list to its bound as a tuple and derives its count (ADR 0081 step 4)

Landing: the commit that adds this section; every Python tree is regenerated after it. The printed set grows by the
codecs that hold a list, or a chain that ends with its scope, of entries of a codec Python prints, handed no flag
input and held to no law.

- A list element is a value of `{Codec}{Element}List`, a subclass of `sce_forge_runtime.bounded.BoundedTuple` and so
  of `tuple`, held to its bound. The value makes it of any iterable you hand it and raises `TooManyElements` past
  the bound. It cannot grow after: replace `msg.items.append(e)` with `msg.items = [*msg.items, e]`, which the
  value holds to the bound again.
- A field that counts a list is gone from the value: the encode writes how many entries the list holds.
- Each entry is written by `encode_source` of the entries' codec's module, so a source presents the list as any
  iterable of sources of that codec.

## A refused decode answers the kind that refused it (ADR 0099, amendment of 2026-11-16)

Landing: the commits that add this section. Every Kotlin, C++ and Python codec is regenerated after it; Rust, Go
and C11 decodes are unchanged, and Swift's only gains one case in its `CodecError`.

The kinds are one vocabulary across every runtime: `NeedMoreBytes`, `LengthOutOfRange`, `TooManyElements`,
`VleWidthOverflow`, `InvalidUtf8`, `UndeclaredEnumValue`, `CapacityExceeded`, `VariantArmNotBuilt`, the five
`Cbor*` and the six `Line*`, each spelled by its language's rule (`codec.ErrVLEWidthOverflow` in Go,
`SCE_FORGE_CODEC_VLE_WIDTH_OVERFLOW` in C11, `CodecError.vleWidthOverflow` in Swift). A runtime declares every
kind, the ones its decodes never answer included, so a match written against one lane's set holds on another.

Kotlin:

- `decode(...)` answers `com.sce.forge.runtime.Decoded<T>`: `Decoded.Ok(value)` or `Decoded.Refused(error)`,
  where it answered `T?`. Where the code wrote `X.decode(c) ?: return fallback`, write
  `X.decode(c).valueOr { return fallback }` (the lambda's parameter is the `Decoded.Refused`, and
  `it.error` the kind); where it wrote `X.decode(c) ?: error(..)`, write `.valueOr { error(..) }`. Code that has
  no use for the kind writes `.valueOrNull()` and keeps its `null` handling; `errorOrNull()` answers the kind.
  A test compares a refusal whole: `assertEquals(Decoded.Refused(CodecError.TooManyElements), X.decode(c))`.
- `SceCursor.readVleU16`, `readVleU32` and `readVleU64` answer `Decoded<UShort>`, `Decoded<UInt>` and
  `Decoded<ULong>`. `SceCursor.refuse`, `SceCursor.lastRefusal` and `SceCursor.lastVleOverflow` are gone: the
  kind is in the `Decoded`.
- `Cbor`'s reads (`readHead`, `readUint`, `readUintUpto`, `readBool`, `readText`, `readBytes`,
  `readBytesExact`, `readArrayLen`, `readMapLen`) answer a `Decoded`, `readHead` of `Cbor.Head(major, value)`
  where it answered a `Pair`, and `skip` answers `Decoded<Unit>` where it answered a `Boolean`.
  `Cbor.lastError` is gone. A CBOR text that is not UTF-8 is refused as `InvalidUtf8`, where it was
  `CborMalformed`, as on every other runtime.
- `ContentLineReader.begin` answers `Decoded<ContentLineReader>`, `next()` a `Decoded<ContentLineProperty?>`
  (`Ok(null)` after `END:`), and every `ContentLineProperty` read a `Decoded`; `nextParam()` answers
  `Decoded<Boolean>`. `ContentLine.lastError`, `ContentLine.refuse`, `ContentLine.fail` and
  `ContentLineReader.failed` are gone; an encode answers its `CodecError?` as before.
- Every `CodecError` case is a `data object`, so `toString()` is its name.
- A generated broadcast log's `Unreadable(seq, why)` names the element decode's kind in `why`.

C++:

- `decode(...)` answers `::SCE::Forge::Decoded<T>`, where it answered `std::optional<T>`. It has
  `std::expected`'s names: `has_value()`, `explicit operator bool`, `operator*`, `operator->` and `error()`, so
  `if (!d) ...; use(*d)` and `d->field()` read as before. Code that declared the result
  `std::optional<T> d = T::decode(c)` declares `auto` or `::SCE::Forge::Decoded<T>`; code that read
  `cursor.last_refusal()` reads `d.error()`, which holds `NeedMoreBytes` as well.
- `SceCursor::read_vle_u16`, `read_vle_u32` and `read_vle_u64` answer `Decoded<std::uint64_t>`.
  `SceCursor::refuse`, `last_refusal` and `last_vle_overflow` are gone.
- Every read of `sce/forge/cbor.h` answers a `Decoded` (each kind the one the Rust reader answers for the same
  bytes; a text that is not UTF-8 is `InvalidUtf8`), and `Cbor::skip` answers `Decoded<Cbor::Skipped>` where it
  answered a `bool`.
- `ContentLine::Reader::begin` answers `Decoded<Reader>`, `Reader::next()` a
  `Decoded<std::optional<Property>>` (an empty optional after `END:`), and every `Property` read a `Decoded`;
  `Reader::failed`, `Reader::error` and `Property::error` are gone.
- `CodecError` gains `InvalidUtf8 = 18`, `CborMalformed = 19`, `CborRequiredKeyMissing = 20`,
  `CborTooDeep = 21` and `CapacityExceeded = 22`; no value moves.
- A generated broadcast log's `<Log>Malformed` holds `error` beside `seq`: `LengthOutOfRange` for a stored
  length past the bound, the element decode's kind otherwise. Code that made one by `{seq}` makes it by
  `{seq, error}`.
- A variant with no catch-all whose tag no arm names cannot occur (`codec/variant-arm-unreachable`); its decode
  now calls `std::abort()` there, where it answered `std::nullopt`, as Rust's `unreachable!` does.

Python:

- `decode(...)` raises the `CodecError` subclass that names the refusal (`NeedMoreBytes`, `LengthOutOfRange`,
  `sce_forge_runtime.cbor.CborMalformed`, `sce_forge_runtime.content_line.LineBadValue`, ...) where it
  answered `None`; its annotation is the class, not `Optional` of it. Where the code wrote
  `v = X.decode(c); if v is None: ...`, write `try: v = X.decode(c) except CodecError as refused: ...`, and read
  the kind from `type(refused)`. A CBOR or content-line decode still restores the cursor before it raises.
- `sce_forge_runtime.codec` gains `CapacityExceeded` and `VariantArmNotBuilt`, which no Python decode raises.
- A generated broadcast log's `read` raises `LengthOutOfRange` for a stored length past the bound and lets the
  element decode's `CodecError` propagate, where it raised a bare `CodecError` with a message.

Go and Swift: `codec.ErrCapacityExceeded` and `codec.ErrVariantArmNotBuilt` are added, and Swift's `CodecError`
gains `capacityExceeded` beside the `undeclaredEnumValue` and `variantArmNotBuilt` the section on Swift's codecs
above adds; a Swift `switch` over `CodecError` that names every case adds it.

## An engine's `error.*` carries its code, and a Mesh reason is the code's declared name (ADR 0106 #111)

Landing: 3dcf8010c8c..f85f49788f2 (every engine raising the record, each runtime's generated `error_reason` tree,
and the Mesh rows spelled by the vocabulary). The vocabulary is `stdlib/engine/error_reason.scxml`: one enum whose
values below 64 are `error.execution` codes and the rest `error.communication` codes, §mesh-16.7's rows among them.

- The `_event.data` of an `error.execution` or `error.communication` an engine raises is the §mesh-10.7.1 record
  `{"errorName":"execution"|"communication","reason":"<code>","detail":"<sentence>"}` on every engine and the
  Interpreter, where it was the sentence alone (or, on Python's undelivered BasicHTTP send, nothing). A document or
  host that read `_event.data` as text reads `_event.data.detail` for the sentence and `_event.data.reason` for the
  code. A host's own refusal of an `<invoke>` keeps the data the host refused with.
- `reason` is the code's declared name in lowerCamel: `expressionFailed`, `targetUnreachable`,
  `transportUnavailable`. A Mesh `CommunicationError`'s `reason` was the upper-case row label
  (`TRANSPORT_UNAVAILABLE`); a guard such as `_event.data.reason == 'TRANSPORT_UNAVAILABLE'` is now
  `_event.data.reason === 'transportUnavailable'`, and a peer that compares the wire text compares the new one.
- The Mesh signal has a code: Rust `Signal::code() -> ErrorReason` beside `reason()`, which now answers
  `code().declared_name()`; Kotlin and Swift `Signal.code` beside `reason`. C++ `SCE::Mesh::ReasonCode` is an alias
  of `SCE::Common::ErrorReason` with the same member names, so `ReasonCode::TransportUnavailable` still compiles;
  `kReasonCodeTable` is a `std::array<ReasonCode, 18>` in §mesh-16.7's row order, no longer pairs of a code and its
  label, and `reasonCodeString` answers the declared name.
- A host that raises an engine error itself names the code: Rust `EventWithMetadata::platform_error(event, reason,
  detail)`, Go `NewPlatformError(event, reason, detail)`, Kotlin `raisePlatformError(event, reason, detail, sendId)`,
  Python `platform_error(reason, detail, send_id=...)`, Swift `EventWithMetadata.platformError(event, reason:,
  message:)`, C++ `IEventRaiser::raiseError(reason, detail, sendId)` and the static engine's
  `EventWithMetadata::platformError(event, reason, detail, sendId)`, C11 `<machine>_raise_platform_error(sm, event,
  reason, detail)`. The code decides the event; a host no longer names `error.execution` beside it.
- The vocabulary gains `capacityExceeded`, raised as `error.execution` where C11 refuses whole what a store it bounds
  cannot hold (an event's data past its slot, a scheduled queue full, a child with no stack room to start).

## A printed Python codec raises the refusals its plan names (ADR 0081 step 4)

Landing: the commit that adds this section; every Python tree is regenerated after it. The printed set grows by the
codecs whose encode can refuse a value: a gate the encode cannot derive (`PresentIfMismatch`), two byte strings of
one shared length that differ (`InconsistentSource`, new in `sce_forge_runtime.codec`), and a derived length past its
field (`LengthOutOfRange`).

- `encode`, `encode_to_bytes` and the module's `encode_source` raise the refusal before they write a byte to the
  sink; catch `CodecError` where a value may be one no frame carries.
- A codec that holds a codec whose encode can refuse writes its frame whole before it hands it to your sink, so a
  refusal leaves the sink as it was.

## A printed Python codec states a length only while its content is absent (ADR 0081 step 4)

Landing: the commit that adds this section; every Python tree is regenerated after it. The printed set grows by the
codecs with a length of byte strings under more than one gate.

- Such a length is `Optional[int]`, `None` by default. Leave it `None` while any byte string it measures is there:
  the encode derives it. Set it only where none is there. A value that sets it beside content of another length
  raises `InconsistentSource`.
- The decode gives it back `None` where it read any of the content.

## A printed Python codec derives a length held in a flag (ADR 0081 step 4)

Landing: the commit that adds this section; every Python tree is regenerated after it. The printed set grows by the
codecs whose length or count is held in a flag of a carrier (`sce:length-field="carrier.flag"`).

- The encode writes that flag from what it measures, whatever bits the value holds there; setting it through the
  flag's setter no longer changes the frame.

## A printed Python codec takes the flag inputs its value does not say (ADR 0081 step 4)

Landing: the commit that adds this section; every Python tree is regenerated after it. The printed set grows by the
codecs that declare `<sce:flag-inputs>` none of which the value says.

- `encode`, `encode_to_bytes` and the module's `encode_source(src, w, ...)` take each input after the sink, as
  `decode` takes it after the cursor. A call of `encode` is unchanged.

## A printed Python codec reads the flag inputs its value says (ADR 0081 step 4)

Landing: the commit that adds this section; every Python tree is regenerated after it. The printed set grows by the
codecs whose value says an input by the field gated on it alone, or by a body it hands the input on to, the Zenoh
undeclarations among them.

- `encode`, `encode_to_bytes` and `encode_source` no longer take an input the value says: drop it from each call.
  `decode` still takes every input.
- The module's `input_<name>(value)` answers what the value says, 0 or 1 (`None` where it can say nothing of it). A
  parent that holds such a codec writes the flag it binds from it; a template parent hands it nothing.
- An encode that holds a body or a list whose entries say an input it also hands them raises `PresentIfMismatch`
  where they disagree, before the first byte.
- A broadcast log over such an element reads the flag off the element on `publish` and stores it, so no entry is
  stored under a flag its bytes disagree with: `publish(publisher, element)` where it was
  `publish(publisher, element, flags)`. A log whose element also takes a flag its value does not say in every value
  takes those as `<Log>GivenFlags` (`publish(publisher, element, given)`). The item a read returns still holds every
  flag in `<Log>Flags`. The fix was landed after this section; the logs before it raised `TypeError` on `publish`.

## A printed Python codec holds a gate group as one field (ADR 0081 step 4)

Landing: the commit that adds this section; every Python tree is regenerated after it. The printed set grows by the
codecs whose fields one gate decides together (two fields on one flag, a length stated where its content is absent,
a disjunction of the codec's own flags, or a flag input), the Zenoh init, join and key-expression bodies among them.

- The fields a group holds are no longer fields of the value. The value has one field named by the gates
  (`flags_has_payload`, `flags_wants_a_or_wants_b`, `s`), holding a dataclass of the arm present, one class for
  each arm (`{Codec}FlagsHasPayloadHasPayload(payload=..)`, `{Codec}FlagsHasPayloadNotHasPayload(payload_size=..)`),
  or `None` where the gates allow no arm. Make the arm you mean; test which one a value holds with `isinstance`.
- The gate flags of the group are derived from the arm on encode; the bits the value holds there are not written.

## A printed Python codec holds two lists of one count as one `Aligned` (ADR 0081 step 4)

Landing: the commit that adds this section; every Python tree is regenerated after it. The printed set grows by the
codecs whose gated list takes its count from a list always there (docs/adr/0065 §6 R5), as
`codec_repeat_unconditional_count` takes its weights' count from its links.

- The arm that holds both lists holds them as one member, `{first}_{second}` (`links_weights`), a value of
  `sce_forge_runtime.bounded.Aligned`. Make it as `Aligned(links, weights)`; it raises `InconsistentSource` where
  the two counts differ, and read each list as `.first` and `.second`. The arm that holds the first list alone holds
  it as its own member, as before.
- Neither list can be set apart from the other: replace the pair whole, which compares the counts again.

## A printed Python codec holds its variant's arm itself (ADR 0081 step 4)

Landing: the commit that adds this section; every Python tree is regenerated after it. The printed set grows by the
codecs that hold a variant whose arms Python prints: a tag field, a tag flag, a peek byte or a tag the caller hands.

- `{Codec}Variant` is no longer a dataclass of `kind` and an optional field for each arm. It is the `Union` of the
  arms' classes, and `body` holds the arm: replace
  `Msg(body=MsgVariant(kind="CodecPut", codec_put=put))` with `Msg(body=put)`, and `msg.body.kind == "CodecPut"`
  with `isinstance(msg.body, CodecPut)`.
- The default arm is `{Codec}Default(tag=.., body=..)`: replace `body.default_tag` with `body.tag` and
  `body.default_body` with `body.body`. Its tag is a `{Codec}UnknownTag`, which raises `ValueError` for a tag an arm
  names, since a frame of that tag reads back as that arm.
- The tag field or flag is derived from the arm on encode: the value no longer has the tag field, and the tag bits
  it holds in a flag set are not written.
- A variant whose caller hands its tag keeps `msg.tag()`; the module's `tag(src)` answers it of any source.

## A printed Python chain sets the flag its entries end on (ADR 0081 step 4)

Landing: the commit that adds this section; every Python tree is regenerated after it. The printed set grows by the
chains that end on their entries' flag or hand each entry what the one before it was, and by their entries.

- The flag a chain's entries end on is written by the chain: a value's own bit there is not written. Set the entries
  as you mean them; the chain marks every entry but the last.
- `encode_source` of a codec with a one-bit flag in a fixed carrier takes, after its inputs, a keyword
  `override_<carrier>_<flag>` for each, `None` by default. A caller that is no chain leaves them out.
- A chain of at least one entry starts with one entry made by default.

## A printed Python codec holds a list to the law its entries say their inputs by (ADR 0081 step 4)

Landing: the commit that adds this section; every Python tree is regenerated after it. The printed set grows by the
codecs that hold a list whose entries say an input the list hands them (docs/adr/0065 §6 R8): a flag of the codec bound
to every entry, an input of its own, or whether the entry before is of a kind.

- Such a list is a `{Codec}{List}Lawful`, a subclass of the runtime's `Lawful` (`sce_forge_runtime/law.py`), made
  of the start and the entries: replace `Msg(entries=[a, b])` with `Msg(entries=MsgEntriesLawful(1, [a, b]))`,
  or `MsgEntriesLawful.of([a, b])` to start from what the first entry says. Its constructor raises
  `PresentIfMismatch` where an entry says otherwise; it reads as its entries (`len`, iteration), and
  `msg.entries.entries` is the list in the class of its bound.
- The flag bound to every entry is derived from the list's start: the value's own bit there is not written.
- An input the list's start says is read off the value by the module's `input_<name>`, not handed to the encode.
- A decode whose entries break the law answers `None`, as a frame a field refuses does.

## A printed Python codec holds a chain in the arm of the gates on its entries (ADR 0081 step 4)

Landing: the commit that adds this section; every Python tree is regenerated after it. The printed set grows by the
codecs whose fields are gated on `<chain>.has(<kind>)` (docs/adr/0065 §6 R6).

- The chain and the fields its memberships gate are one group field, as a flag's group is: each arm a dataclass
  that holds the chain as `{Arm}Chain`, a tuple made only where it holds an entry of each kind the arm says and of
  none it clears (`PresentIfMismatch` otherwise). Replace `Msg(extensions=[..], payload=..)` with
  `Msg(<group>=<Arm>(extensions=<Arm>Chain([..]), payload=..))`, where `<group>` is the group's field and `<Arm>`
  the class of the arm the chain's kinds select, both as the module names them.
- Where the one gate is on a bare entry, the arm holding it holds `{Arm}Placed(rest, place)`: the other entries
  and where the bare entry stands. It reads as the whole chain, the bare entry made at its place.
- A group made by default holds the arm present while no gate holds; before, it held the first arm.
- Every printed module whose codec has a variant defines `ARM_CLASSES`, the class of the arm each tag names.

## A printed Python codec holds each integer to its field's width (ADR 0081 step 4)

Landing: the commit that adds this section; every Python tree is regenerated after it. No codec joins or leaves the
printed set.

- Each integer element, a flag set's carrier, a group's member and a length the value states among them, is held in
  `{Codec}{Element}Int`, a subclass of `sce_forge_runtime.bounded.BoundedInt` that names the field's `BITS` (the
  type's, or a fixed field's bits on the wire where fewer) and whether it is `SIGNED`. The value's `__setattr__`
  makes it of the `int` it is handed, so `Frame(msg_id=5)` and `frame.msg_id = 5` are unchanged.
- A number past the width raises `OverflowError` where it is set; before, the encode wrote the bits the field holds
  of it. Where code relied on that, mask the number itself (`frame.seq = n & 0xFFFF`), or keep it within range.
- A decode reads a signed field's bits as their two's complement: an `int8` frame byte `0xFB` reads as `-5`, where
  it read as `251`.
- A source handed to `encode_source` presents each integer as that class, as the module's `Protocol` says.

## A printed Python CBOR map holds each entry in the class of its bound (ADR 0081 step 4)

Landing: the commit that adds this section; every Python tree is regenerated after it. Every CBOR map is printed.

- An unsigned integer entry is held in `{Codec}{Entry}Int` (`BoundedInt`), a text in `{Codec}{Entry}Text`
  (`BoundedText`), a byte string in `{Codec}{Entry}Bytes` (`BoundedBytes`, an exact `sce:length` its least and its
  most), and a list of records in `{Codec}{Entry}List` (`BoundedTuple`), each made where the entry is set, so
  `Map(source="x", id=bytes(16))` is unchanged. A value past its bound raises where it is set: `LengthOutOfRange`
  for a text or byte string, `TooManyElements` for a list, `OverflowError` for an integer; before, the encode raised
  `CborOutOfRange` or `CborWrongLength` for it.
- A list of records reads as a tuple: compare it with a tuple, or `list(map.entries)`.
- The encode is the module's `encode_source(src, w)`; `encode` calls it. It raises `CborOutOfRange` before the first
  byte for a negative value of a signed enum, a list short of its lower count, and a record whose text, byte string
  or integer is past its bound. The class's `_encode_record_<alias>` staticmethods are now module functions.

## A printed Python content-line component is encoded over any source (ADR 0081 step 4)

Landing: the commit that adds this section; every Python tree is regenerated after it. Every content-line component
is printed.

- The encode is the module's `encode_source(src, w)`, over any object the module's `{Codec}Source` `Protocol`
  describes, a line record over `{Codec}{Entry}LineSource`; `encode` calls it. A repeated property and a line of
  values are read as a `Sequence`, so a source may present a tuple as well as a list.
- An integer property, and a line record's integer value, is held in `{Codec}{Entry}Int` (`BoundedInt`), made where
  it is set, so `Event(sequence=3)` is unchanged; a number past the width raises `OverflowError` there. Before, the
  encode raised `LineBadValue` for it. An integer in a repeated property's list is still refused by the encode
  with `LineBadValue`.
- A refused value leaves the sink untouched: the component is written into a buffer first. Before, the lines before
  the refused one had reached the sink. The refusal now carries the entry's id as its message.

## Every Python codec is printed from its plan, or refused by name (ADR 0081 step 4)

Landing: the commit that adds this section; every Python tree is regenerated after it. No codec of the repository
moves: each was printed already.

- A codec whose plan uses a form the Python printer does not lower is no longer generated with the template's
  encode: `generate` refuses it as `generate/unsupported-feature`, naming the form (a `float32`, `float64` or
  `bool` field, or two arms whose codecs are one Python class), and so is a codec or a document that imports it.
  Such a codec is held in an integer, or its arms in codecs of their own. A field of part of its bytes in a frame
  written field by field is no such form: the parser refuses it on every backend.
- A value with a variant holds the arm itself in `body`, as every printed codec has since ADR 0081's twelfth
  Python landing: read the arm by `isinstance(value.body, ArmCodec)`, not by `value.body.kind`.

## A printed Python codec holds a list to its law in the arm of a gate and beside a gated list (ADR 0081 step 4)

Landing: the commit that adds this section; every Python tree is regenerated after it. No codec of the repository
outside the resources changes: none used the forms. The printed set grows by `codec_repeat_flag_forward_group`,
`codec_repeat_flag_aligned_group` and `codec_repeat_flag_aligned_always` of the resources, which `generate` had
refused by name.

- A codec whose own flag input is bound to every entry of a list one side of a gate holds says the input by the
  list's start: `input_<name>(src)` answers the start where the value's group holds the arm that holds the list,
  and `None` in any other arm. The encode takes no argument for the input; the decode takes it and holds the list
  it read to the law from it.
- Two lists of one count of which one is held to its law are one `Aligned` of the arm, that list a
  `{Codec}{List}Lawful` in it: make the pair as `Aligned(MsgLinksList(links), MsgWeightsLawful(1, weights))` or with
  `MsgWeightsLawful.of(weights)`, and read the list held to its law as `.first` or `.second`, which reads as its
  entries. The flag bound to every entry is derived from that list's start: the value's own bit there is not
  written.

## A Swift codec's encode is printed from its plan, one form at a time (docs/adr/0081 step 5)

Landing: the commit that adds this section, and each later one that names a form below.

- A Swift codec the printer prints declares `public protocol {Codec}Source`, one read-only property per element
  the value presents, and `{Codec}.encodeSource(_:into:)` over any type that conforms. The generated struct conforms,
  and its `encode(into:)` is `encodeSource` of itself, so a call site that encodes the struct is unchanged. A host
  type that declares the properties is encoded with no copy into the struct. A type of the consumer's own module
  named `{Codec}Source` is renamed.
- The forms printed so far: a frame laid out by byte of numbers each always there (an integer, a flag set presented
  whole, a value of an imported enum), none derived, with no flag input. A codec that holds another form keeps its
  template's encode, unchanged, until a later landing names it here.
- A one-bit flag of a printed codec that a parent may set in place of the value's own (the flag a chain's entries end
  on) is a member of `{Codec}.Overrides`, `nil` by default, and `encodeSource` takes `overrides:` last, defaulting to
  none set.
- A number written in turn (a fixed field after a variable-length one, a variable-length integer) is printed: the
  frame is appended to field by field, as the template's encode appended it. The bytes do not change.
- A number a gate decides is printed: the source presents it as an optional, and the flag that gates it is derived
  from its presence. A value whose own bit says otherwise than the field's presence was written with that bit by the
  template; it is now written with the bit the field's presence says, which is the frame its decode reads back. A
  flag input the value does not say is a labelled `UInt8` parameter of `encodeSource` and `encode(into:)` after the
  sink, as it is of `decode`, unchanged at a call site. A gate the encode cannot derive is a check: a value that
  contradicts it throws `CodecError.presentIfMismatch` before the first byte, and fields that each say one flag and
  disagree throw the new `CodecError.inconsistentSource`; a consumer that switches over `CodecError` exhaustively
  adds that case.
- Every Swift codec decodes its frame into locals named by its fields and makes the value of them once the frame is
  read. The wire and the public API of a codec the printer does not print are unchanged.
- A byte string or text of a printed codec is held in `BoundedBytes<{Codec}.{Field}Bound>` or
  `BoundedText<{Codec}.{Field}Bound>` (`SceForgeRuntime`), whose failable initializer is the one door: a value
  outside the bound is `nil`, and no encode is handed one. Read the bytes as `.bytes`, the text as `.text`, and the
  count on the wire as `.byteCount`. The length or size that measures it (a field, or the bits of a flag) is derived
  by the encode: a length field is no member of the value and no parameter of its initializer, and a length held in
  a flag is written as the bytes say whatever the value's own bits say. A call site moves from
  `CodecLengthRef(msgId: 7, len: 2, payload: [0x10, 0x20])` to
  `CodecLengthRef(msgId: 7, payload: BoundedBytes([0x10, 0x20])!)`, or binds the bounded value with a check of its
  own first.
- A flag input the value of a printed codec says by the field gated on it alone (docs/adr/0065 §6 R4a; the Zenoh
  wire expression's `N`, the open body's `A`) is no parameter of `encodeSource` and `encode(into:)`: the encode reads
  it off the value, so no value contradicts it and no `presentIfMismatch` is thrown for it. `decode` still takes it.
  `{Codec}.input{Name}(_:)` answers it, 1 or 0, off any source. A call site moves from
  `CodecZenohWireexpr(id: 5, suffix_len: 2, suffix: "hi").encode(into: &sink, N: 1)` to
  `CodecZenohWireexpr(id: 5, suffix: BoundedText("hi")!).encode(into: &sink)`. A codec of the template's encode that
  holds a printed one hands it no such input. A Swift broadcast log over such an element reads the flag off the
  element: `publish` takes `given: GivenFlags` of the others, or nothing where the element says every one, and an
  item still holds them all in `Flags`. The generic parameter of `encodeSource` is now named `Source`.
- An embedded body of a codec the printer prints is printed: the protocol requires it as a source of the body's
  codec, `associatedtype {Field}_Source: {Body}Source`, which the generated struct binds to the body's struct
  (`public typealias {Field}_Source = {Body}`), so a host type presents a body of its own type. The encoded length
  of a body (`sce:length-from`) is derived: it is no member of the value and no parameter of its initializer, and
  the encode writes the count of the bytes the body encodes to. A call site moves from
  `CodecZenohTimestampExt(ext_size: 4, ts: ts)` to `CodecZenohTimestampExt(ts: ts)`. A codec that hands its own
  input on to a body that says it (`CodecZenohDeclKexpr`'s `N`) says it too, and its encode takes no `N`.
- A list or a chain of entries of a codec the printer prints is printed (docs/adr/0065 §6 R2, R7): the value holds it
  in `BoundedList<{Entry}, {Codec}.{Field}Bound>` (`SceForgeRuntime`), a collection of the entries whose failable
  initializer is the one door, the bound being the list's `max-count` or the chain's `max-depth` and one entry at
  least for a chain closed by its entries' flag. The protocol requires each entry as a source of the entry codec,
  `associatedtype {Field}_Entry: {Entry}Source`, bound by the generated struct to the entry's struct. A list past its
  bound is no value, so the encode no longer throws `tooManyElements`; the decode still does. The count that measures
  the list is derived: it is no member of the value and no parameter of its initializer. A chain closed by its
  entries' flag sets that flag on every entry but the last, whatever the entry presents. Read the entries by
  iterating the list, or as `.entries`; an array literal compared with the list compares with `.entries`. A call
  site moves from `CodecRepeatBasic(num_frags: 2, frags: [a, b])` to `CodecRepeatBasic(frags: BoundedList([a, b])!)`.
  A list held to the law of the inputs its entries say, or held by a gate group, keeps its template's encode.
- The catch-all arm of every Swift variant holds its tag as `{Codec}UnknownTag` (docs/adr/0065 §6 R3), printed or
  not: `{Codec}UnknownTag(n)` answers `nil` for a tag an arm names or one past the tag's bits, and `.value` is the
  number. A call site moves from `.default(tag: 9, body: b)` to
  `.default(tag: CodecVariantDispatchUnknownTag(9)!, body: b)`, and a read of the tag from `tag` to `tag.value`.
- A variant every arm of which is a codec the printer prints is printed. The value's `body` is
  `{Codec}Variant`, now a typealias of the generic `{Codec}Arms<..>` bound to the arm codecs' values, with the
  same case names, so a pattern or a value made of the arm structs is unchanged. The protocol requires each arm
  as a source of its codec (`associatedtype {Arm}_Arm`, `Default_Arm` for the catch-all), so a host's type
  presents a `{Codec}Arms` of its own arm types. The tag field or flag is derived from the arm: a tag field is no
  member of the value and no parameter of its initializer, and a flag the tag fills keeps the carrier's other bits.
  Read a value's tag as `body.tag`. A call site moves from `CodecVariantDispatch(msg_id: 1, body: .x(a))` to
  `CodecVariantDispatch(body: .x(a))`. A parent that embeds such a variant derives the flag it dispatches it by
  from `body.tag`, as before from the arm.
- A gate group of numbers, byte strings and texts (ADR 0065 §6 R4b, R4c), decided by flags of the codec's own
  carriers or by flag inputs, is printed. Its members are no properties of the value: the value holds the group
  in one property named as every backend names it (`flags_wants_a_or_wants_b`), of a type of its own
  (`{Codec}{Gates}`): an enum with a case for each arm, holding the arm's members by name, or a struct of the one
  arm; optional where the gates may name no arm, and otherwise starting at the arm of every gate clear. The
  gates are derived from the arm, and an input the group decides is said by it (`{Codec}.input{Name}(_:)`). A read
  moves from `entry.short_value` to `if case .notWide(let short) = entry.wide`, and a call site from
  `CodecChainFlagEntry(header: h, short_value: 7, long_value: nil)` to
  `CodecChainFlagEntry(header: h, wide: .notWide(short_value: 7))`. A group of a chain's memberships, one whose
  arm holds two lists of one count, and one that holds a body or a list keep their template's encode.
- A gate group that holds a body or a list of a printed codec, or a length or a count the value states on the
  side where what it measures is absent, is printed as the group above, its type now generic over the source of
  each body and list (`{Codec}{Gates}<{Field}_Source, {Field}_Entry>`), which the value binds to the codecs' own
  values: a pattern or a value made of the body structs is unchanged, and a host's type presents the group of
  its own body and entry types. The stated length is a member of the arm where its content is absent and is
  derived on the other side. A call site moves from
  `CodecZenohValueZbuf(value_len: 3, value: [1, 2, 3], encoding: nil, slice_count: nil, slices: nil)` to
  `CodecZenohValueZbuf(after_shm: .notAfterShm(value: BoundedBytes([1, 2, 3])!))`, and from
  `CodecZenohInterest(header: h, id: 1, body: b, extensions: nil)` to
  `CodecZenohInterest(header: h, id: 1, header_current_or_future: .current(body: b), extensions: nil)`.
- A list whose entries say the inputs it hands them (ADR 0065 §6 R8) is printed, held in the runtime's
  `Lawful<BoundedList<..>, {Codec}.{Field}Law<..>>`, which reads as the list and holds the start the value gives
  it (`start`: a `Bool` for a flag the list hands every entry, `SceFixedStart()` for an input a chain supplies
  from the entry before, `SceStarts(a, b)` for both). The flag bound to the input is derived from the start, and
  no longer a bit the value sets. A call site moves from
  `CodecRepeatFlagCarrier(head: 0x01, count: 1, entries: [e])` to
  `CodecRepeatFlagCarrier(head: 0, entries: Lawful(start: true, list: BoundedList([e])!)!)`, whose door answers
  `nil` where an entry says other than the start.
- Two lists of one count (ADR 0065 §6 R5) are printed: the value holds the group of the flag that gates the
  second, whose arm that holds both holds them as one runtime `Aligned` (`Aligned(first, second)` answers `nil`
  for two counts), and whose other arm holds the first alone; the count and the flag are derived. A call site
  moves from `CodecRepeatUnconditionalCount(options: 1, links_len: 2, links: l, weights: w)` to
  `CodecRepeatUnconditionalCount(options: 0, options_h: .h(links_weights: Aligned(l, w)!))`, with `l` and `w`
  each a `BoundedList` of its field's bound.
- A chain whose kinds of entry gates ask for (ADR 0065 §6 R6) is printed. The chain and the fields its kinds
  decide are one property, the group named after the chain and its gates, whose arm says which kinds the chain
  holds; each arm holds the chain as the runtime's `SceChain<Entry, {Codec}.{Chain}Bound, Has, Lacks>`, made by
  its door of a `BoundedList` that holds an entry of each kind of `Has` and of none of `Lacks` (`nil` for any
  other), each kind the codec's `{Codec}.{Chain}Kind{K}<Entry>`. Where the one gate names an entry whose
  identifier is all it is, the arm where it holds holds `ScePlaced(rest:place:)`: the other entries, and where
  that entry stands; do not put it in `rest`, the encode writes it at `place`. A call site moves from
  `CodecChainHasTagged(header: 0, entries: [e7], priority: 1, checksum: 2)` to
  `CodecChainHasTagged(header: 0, entries_has_0x7_has_0x9_header_wide: .has0x7(entries: SceChain(BoundedList([e7])!)!, priority: 1, checksum: 2))`,
  and from `CodecChainHasMarker(header: 0x80, extensions: [m, e], slice_count: 0, slices: [], ..)` to
  `CodecChainHasMarker(header: 0x80, extensions_has_0x12: .has0x12(extensions: ScePlaced(rest: [e], place: 0)!, slices: s))`.
- `CodecZenohErr` is printed: its extensions are a `BoundedList` of one entry or more, its payload a
  `BoundedBytes`, and `payload_len` and the header's `E` and `Z` are derived.
- A length or a count of content under gates of its own (ADR 0058 §1, `CodecLengthStated.span_len`) is an
  optional of a printed value: state it only where none of the content is there, `nil` otherwise; a decoded
  value holds `nil` where some of the content was in the frame. Stating another number beside the content is
  refused with `inconsistentSource`.

## A printed Kotlin codec derives its byte strings' lengths, and holds each byte string in the value class of its bound (ADR 0081 step 4)

Landing: the commit that adds this section; every Kotlin tree is regenerated after it. It moves the positional
codecs whose elements are integers, flag sets, enums and byte strings, each always there, whose every derived
element is the length of one byte string held in a field of its own, and whose encode refuses nothing (the codecs
`sce_build::kotlin_codec_printed_file` answers `Some(true)` for). Every other Kotlin codec is unchanged.

- A length the encode derives is no longer a property of the data class: `msg.len` is gone, the constructor takes
  no `len =`, `copy` takes none, and `decode` gives none back. The encode writes the length of the bytes it writes,
  less or more what `sce:length-arith` says. Drop the length from your constructor calls; read
  `msg.payload.bytes.size` where you read it.
- A byte string element is a value of a value class the file declares, `{Codec}{Element}Bytes` (for example
  `CodecLengthRefPayloadBytes`), whose constructor is private. `{Codec}{Element}Bytes.of(bytes)` makes one of bytes
  within the element's bound and answers `null` past it; `LEAST` and, where the protocol states one, `MOST` name
  the bound, and `fewest()` makes the value the data class holds by default. Write
  `CodecLengthRef(msgId = 1u, payload = CodecLengthRefPayloadBytes.of(bytes) ?: return ...)` where you wrote
  `payload = bytes`, and read `msg.payload.bytes` where you read `msg.payload`. A payload past its bound is refused
  where you make it, not at `encode`.
- `encode` no longer answers `CodecError.LengthOutOfRange` for a byte string past its bound, as no value holds one,
  so `encodeToByteArray()` answers `ByteArray`, not `ByteArray?`: drop the `?:` or `!!` after it, which kotlinc
  warns of, and `-Werror` refuses.
- The data class implements `{Codec}Source`, an interface with a property for each element the value presents, and
  `{Codec}.encodeSource(src, w)` of its companion object encodes any implementation of it: the data class is one,
  and so is any class of yours that presents those properties. Each element's property is read by the name it had,
  so a read `msg.msgId` is unchanged.
- `decode` answers `Decoded` as every Kotlin decode does (ADR 0099, amendment of 2026-11-16). Where it read bytes
  its element's class does not hold, it answers `Decoded.Refused(CodecError.LengthOutOfRange)`, the kind its guard
  refuses such a frame with; a list's class answers `TooManyElements`, and a printed CBOR map's entries their CBOR
  kinds. Match on the kind as you match on any refusal.

## A printed Kotlin codec holds text to its bound and derives the flag of a gated element (ADR 0081 step 4)

Landing: the commit that adds this section; every Kotlin tree is regenerated after it. The printed set grows by the
codecs that also hold a text, an element a flag of the codec's own gates, or a length gated beside its content.

- A text element is a value of `{Codec}{Element}Text`, a value class over a `String` whose constructor is private.
  `{Codec}{Element}Text.of(text)` makes one of a text within the element's bound in UTF-8 bytes and answers `null`
  past it, or for a text no UTF-8 holds (a lone surrogate). Write `name = CodecXNameText.of(text) ?: return ...`
  where you wrote `name = text`, and read `msg.name.text` where you read `msg.name`. A length derived from a text
  is gone from the data class, as one derived from a byte string is.
- An element a gate decides is `null` where it is absent, as before, and a byte string or a text a gate decides is
  the optional of its value class. The flag that gates it is now derived: the encode sets it exactly where the
  element is there and clears it where it is not, whatever bit the carrier you hand it holds. Stop setting the flag
  before you encode; a value whose flag disagreed with its element is now written as the element says.

## A printed Kotlin codec derives the encoded length of a body it holds (ADR 0081 step 4)

Landing: the commit that adds this section; every Kotlin tree is regenerated after it. The printed set grows by the
codecs that hold a body of a codec Kotlin prints, which is handed no flag input.

- A field that holds the encoded length of a body (`sce:length-from`) is gone from the data class: the encode writes
  the length of the frame it writes for the body. Drop it from your constructor calls and `copy` calls.
- The body's property is still the body's data class, so `msg.ts.seconds` reads as before. `{Codec}Source`
  presents it as `{Body}Source`, so a class of yours that implements the parent's interface presents the body as
  any implementation of the body's interface, and `{Codec}.encodeSource` writes it through `{Body}.encodeSource`.

## A printed Kotlin codec holds a list to its bound as a value class and derives its count (ADR 0081 step 4)

Landing: the commit that adds this section; every Kotlin tree is regenerated after it. The printed set grows by the
codecs that hold a list, or a chain that ends with its scope, of entries of a codec Kotlin prints, handed no flag
input and held to no law.

- A list element is a value of `{Codec}{Element}List`, a value class over a `List` of the entries' codec's
  `{Entry}Source`, where it was a `MutableList` of the entries' data class. `{Codec}{Element}List.of(entries)`
  makes one of a list within the bound, copying it, and answers `null` past the bound. Replace
  `msg.items.add(e)` with `msg.items = CodecXItemsList.of(msg.items.entries + e) ?: return ...`, and read
  `msg.items.entries` where you read `msg.items`; an entry read from it is the entry's `{Entry}Source`, whose
  properties read as the data class's did.
- A field that counts a list is gone from the data class: the encode writes how many entries the list holds.

## A printed Kotlin codec answers the refusals its plan names (ADR 0081 step 4)

Landing: the commit that adds this section; every Kotlin tree is regenerated after it. The printed set grows by the
codecs whose encode can refuse a value: a gate the encode cannot derive (`CodecError.PresentIfMismatch`), two byte
strings of one shared length that differ (`CodecError.InconsistentSource`, new in `com.sce.forge.runtime`), a
derived length past its field (`CodecError.LengthOutOfRange`), and what a codec it holds refuses.

- `encode` and `{Codec}.encodeSource` answer the refusal before they write a byte to the sink, and
  `encodeToByteArray()` answers `null` for it: keep the `?:` after it for such a codec. A `when` over `CodecError`
  of your own gains the `InconsistentSource` case.
- A length two byte strings share, and a length a held codec's frame is measured by, is gone from the data class,
  as every derived length is.
- A codec that holds a codec whose encode can refuse writes its frame whole before it hands it to your sink, so a
  refusal leaves the sink as it was.

## A printed Kotlin codec states a length only while its content is absent (ADR 0081 step 4)

Landing: the commit that adds this section; every Kotlin tree is regenerated after it. The printed set grows by the
codecs with a length the value states while every byte string it measures is absent.

- The length's property is now the optional of its type (`UByte?`), `null` by default. Leave it `null` where any
  content it measures is there: the encode writes the content's length. Set it only where none is, to the length
  the frame says of absent content.
- A value that states it beside content of another length is refused with `CodecError.InconsistentSource`.
- `decode` gives it back `null` where it read any of the content, and the number the frame holds where it read none.

## A printed Kotlin codec derives a length held in a flag of a carrier (ADR 0081 step 4)

Landing: the commit that adds this section; every Kotlin tree is regenerated after it. The printed set grows by the
codecs whose byte string's length is held in a flag of a carrier (`sce:length-ref="carrier.flag"`).

- The encode writes the byte string's length into the flag's bits, whatever the carrier you hand it holds there;
  stop setting those bits before you encode. The carrier's other flags are written as you set them.
- The byte string is held in the value class of its bound, as every printed byte string is.

## A printed Kotlin codec takes the flag inputs its value does not say (ADR 0081 step 4)

Landing: the commit that adds this section; every Kotlin tree is regenerated after it. The printed set grows by the
codecs that take flag inputs (`<sce:flag-inputs>`) their value does not say.

- `encode(w, input...)` and `decode(cursor, input...)` take each input as before. `{Codec}.encodeSource(src, w,
  input...)` takes the same inputs after the sink, each a `UByte`.
- A field gated on an input is held to it: a value that holds the field where the input you hand says it is
  absent, or leaves it out where the input says it is there, is refused with `CodecError.PresentIfMismatch`
  before a byte is written.

## A printed Kotlin codec reads the flag inputs its value says (ADR 0081 step 4)

Landing: the commit that adds this section; every Kotlin tree is regenerated after it. The printed set grows by the
codecs whose value says a flag input: the one field gated on the input alone, or a body that says it.

- `{Codec}.encodeSource(src, w, ...)` takes only the inputs the value does not say. `{Codec}.input<Name>(src)`
  answers one it says, as a `UByte`, off any source.
- `encode(w, input...)` still takes every input, and answers `CodecError.PresentIfMismatch` where one you hand
  disagrees with what the value says, so `encodeToByteArray(...)` answers `ByteArray?` for such a codec. Hand what
  the value says, or call `encodeSource` and hand nothing for it.

## A printed Kotlin codec derives its variant's tag from the arm it holds (ADR 0081 step 4)

Landing: the commit that adds this section; every Kotlin tree is regenerated after it. The printed set grows by the
codecs with a variant whose arms are printed codecs: a tag of their own, a peek byte, a tag the caller hands, and a
parent whose carrier's bits the arm of an embedded body's variant fills (`<sce:variant-dispatch>`).

- The value no longer holds the tag field (`msg_id` and the like): the encode writes the tag of the arm `body`
  holds. Drop the field from a constructor call and stop setting it; read the arm instead (`value.body is
  {Codec}Variant.{Arm}`). A carrier flag the tag or a parent tag fills is written whatever its bits hold.
- Each arm of `{Codec}Variant` holds `{Arm}Source`, the arm codec's interface, where it held the arm's data class.
  A data class still makes one (`{Codec}Variant.{Arm}({Arm}(...))`); a read of a derived element of the arm, or
  a call of its `encode`, goes through the arm's own data class (`(arm.body as {Arm})`), or `{Arm}.encodeSource`.
- The catch-all, `{Codec}Variant.Default`, holds its tag as `{Codec}UnknownTag`, which only
  `{Codec}UnknownTag.of(tag)` makes, answering `null` for a tag an arm names or the bits do not hold; read the
  number as `.tag.tag`. A caller-tag codec's `tag` answers the number as before.

## A printed Kotlin codec reads the flag inputs its variant's arms say (ADR 0081 step 4)

Landing: the commit that adds this section; every Kotlin tree is regenerated after it. The printed set grows by the
codecs whose variant's arms say a flag input, a body that says one in some of its values only, and their parents.

- `{Codec}.input<Name>(src)` answers what the arm `src.body` holds says. Where some arm does not read the input,
  or a body says it in some of its values only, it answers `UByte?`, `null` where the value says nothing of it:
  test for `null` before you compare it.
- `encode(w, input...)` refuses an input you hand only where the value says another; where it says nothing, what
  you hand is not checked. A parent refuses a body, an entry or an arm that says otherwise than it hands it with
  `CodecError.PresentIfMismatch`, before a byte is written.

## A printed Kotlin codec holds a gate group as one property (ADR 0081 step 4)

Landing: the commit that adds this section; every Kotlin tree is regenerated after it. The printed set grows by the
codecs that hold a group of a flag of their own or of a flag input (ADR 0065 §6 R4b, R4c): two elements one flag
decides, a length stated on the side without its content, and a disjunction of flags.

- The members of a group are no properties of the data class. The group is, named as every backend names it
  (`flags_has_payload`, `s`): `{Codec}{Gates}`, a sealed class of a data class for each arm (`{Codec}{Gates}.HasPayload`,
  `.NotHasPayload`), or one data class where the group has one arm. It is `null` where the gates allow no arm.
  Replace `value.payload = bytes` with `value.flags_has_payload = {Codec}FlagsHasPayload.HasPayload(payload = ...)`,
  and a read of a member with a `when` over the arm (`is {Codec}FlagsHasPayload.HasPayload -> it.payload`).
- An arm holds each member always there, typed as an element alone is: a number as its type, a byte string, a text
  or a list in the class of its bound, a body as `{Body}Source`. An arm's properties are `val`: make a new arm to
  change one.
- The flags the group's gates read are derived from the arm the value holds; whatever their bits hold is written
  over. A flag input a group decides is said by the value (`{Codec}.input<Name>(src)`) and no longer handed to the
  encode over a source.
- A value made by default holds the arm present while no gate holds (`.NotHasPayload()`), as the Rust, C++ and
  Python values do; it first held the first arm (`.HasPayload()`). A value you made by default and encode without
  setting the group now writes its gates clear.

## A printed Kotlin codec holds two lists of one count as one `Aligned` (ADR 0081 step 4)

Landing: the commit that adds this section; every Kotlin tree is regenerated after it. The printed set grows by the
codecs that write one count for a list always there and a list one flag gates (ADR 0065 §6 R5).

- The arm of the group that holds both lists holds them as one member, `{first}_{second}` (`links_weights`), a
  `com.sce.forge.runtime.Aligned<{First}List, {Second}List>`, which only `Aligned.of(first, second)` makes,
  answering `null` for two lists of different counts. Read the lists as `.first` and `.second`. The arm that holds
  the first list alone holds it as a member of its own name.
- Every printed list class implements `com.sce.forge.runtime.Counted`: `.size` is how many entries it holds.

## A printed Kotlin chain sets its entries' flag and hands on the entry before (ADR 0081 step 4)

Landing: the commit that adds this section; every Kotlin tree is regenerated after it. The printed set grows by the
chains that end on an entry's flag and that hand each entry what the entry before it was.

- A printed codec that presents one-bit flags of a fixed carrier declares `{Codec}Overrides`, a `Boolean?` for each,
  and its `encodeSource` takes `overrides: {Codec}Overrides? = null` last. A caller that sets none passes nothing;
  a flag it sets is written in place of the value's.
- A chain writes the flag its entries end on itself: whatever the entries' own flag holds is written over, set on
  every entry but the last. Stop setting it on the entries you build.
- An entry handed what the entry before it was is handed it by the chain's walk; an entry that says such an input
  is refused with `CodecError.PresentIfMismatch` where it says otherwise than the entry before it is.

## A printed Kotlin chain closed by its entries' flag holds one entry at least (ADR 0081 step 4)

Landing: the commit that adds this section; every Kotlin tree is regenerated after it. The printed set grows by the
codecs that hold a chain closed by its entries' flag, which holds one entry or more.

- The chain's class names `LEAST`, and its `of` answers `null` for fewer entries: a chain you build holds one entry
  at least, as every frame of it does.
- A value made by default holds `LEAST` entries, each its entry codec's value made by default, where it held none.

## A printed Kotlin codec holds a chain in the class of the kinds its gates say (ADR 0081 step 4)

Landing: the commit that adds this section; every Kotlin tree is regenerated after it. The printed set grows by the
codecs whose fields a gate on a chain's entries decides.

- The chain and the fields its kinds decide are one property, the group named after the chain and its gates, as a
  flag's group is; the arm you hold says which kinds the chain holds.
- Each arm holds the chain as `{Codec}{Chain}Has..Lacks..Chain`, made by `of` of entries that hold an entry of each
  kind the arm names after `Has` and of none after `Lacks`; `of` answers `null` for any other list. Read its entries
  by `.entries`.
- A value made by default holds the arm where no gate holds, where it held the fields with no chain kind.

## A printed Kotlin codec holds a bare entry's place, not the entry (ADR 0081 step 4)

Landing: the commit that adds this section; every Kotlin tree is regenerated after it. The printed set grows by the
codecs whose one gate names an entry of a chain whose identifier is all it is.

- In the arm where that gate holds, the chain is `{Codec}{Chain}Has{Kind}Placed`, made by `of(rest, place)`: the other
  entries, and where the entry of the kind stands among them. Do not put that entry in `rest`: the encode writes it
  at `place`. `of` answers `null` where an entry before the place is of the kind.
- A decoded value takes the first entry of the kind out of the chain it read; read the others by `.rest` and where
  it stood by `.place`.

## A printed Kotlin codec holds a list to the law its entries say their inputs by (ADR 0081 step 4)

Landing: the commit that adds this section; every Kotlin tree is regenerated after it. The printed set grows by the
codecs that hold a list whose entries say a flag input the list hands them.

- Such a list is `{Codec}{Element}Lawful`, made by `of(list, start{Input} = ..)`: the list in the class of its bound
  and, for each input the list hands every entry, the value it hands them. `of` answers `null` where an entry says
  otherwise than the start, or than whether the entry before is of the kind a chain waits for.
- The flag the codec writes for such an input is the start: stop setting it on the value. Read the entries by
  `.entries` and the start by `.start{Input}`.

## A printed Kotlin CBOR map holds each entry in the class of its bound (ADR 0081 step 4)

Landing: the commit that adds this section; every Kotlin tree is regenerated after it. Every CBOR map is printed.

- A text entry is `{Codec}{Entry}Text`, a byte string `{Codec}{Entry}Bytes` (an exact `sce:length` its least and its
  most) and a list of records `{Codec}{Entry}List`, each made by `of(..)`, which answers `null` past the bound. Write
  `Envelope(id = EnvelopeIdBytes.of(id) ?: .., source = EnvelopeSourceText.of(machine) ?: .., ..)`; read `.text`,
  `.bytes` or `.entries`. Before, the encode refused such a value with `CborOutOfRange` or `CborWrongLength`.
- `Envelope()` now holds a 16-byte zero id, so it encodes; before, its empty id was refused.
- The encode is the companion's `encodeSource(src, w)`; `encode` and `encodeToByteArray` call it and keep their
  signatures. It answers `CborOutOfRange` before the first byte for a negative value of a signed enum, a list short
  of its lower count, and a record whose text or byte string is past its bound.
- The mesh's `stamp(envelope, tag)` answers `null` for a vector past its 64 entries.

## A printed Kotlin content-line component is encoded over any source (ADR 0081 step 4)

Landing: the commit that adds this section; every Kotlin tree is regenerated after it. Every content-line component
is printed.

- The encode is the companion's `encodeSource(src, w)`, over any object that implements `{Codec}Source`, a line
  record over `{Codec}{Entry}LineSource`; `encode` and `encodeToByteArray` call it and keep their signatures. The
  value and its line records hold what they held.
- A refused value leaves the sink untouched: the component is written into a staged sink first. Before, the lines
  before the refused one had reached the sink. The encode's answer names the rule, as it did.

## A printed Go codec is made by its constructor and read through its methods (ADR 0081 step 4)

Landing: the commit that adds this section; every Go tree is regenerated after it. It moves the positional codecs
whose elements are integers, flag sets and enums, each always there, written whole, in bytes they share, or as a
variable-length integer, which derive no element and whose encode refuses nothing (the codecs
`sce_build::go_codec_printed_file` answers `Some(true)` for). Every other Go codec is unchanged.

- The value's fields are unexported. Read an element through its method, which has the name the field had:
  `frame.MsgId` is `frame.MsgId()`. A flag's accessor and setter (`frame.Reliable()`, `frame.SetReliable(true)`)
  are unchanged and read and write the carrier the value holds.
- Make a value with `Make{Codec}`, which takes every element in declaration order and returns the value, not a
  pointer: `&pkg.Frame{MsgId: 1, Length: 2, Payload: 3}` is `pkg.MakeFrame(1, 2, 3)`, and `v.MsgId = 4` is
  `v = pkg.MakeFrame(4, v.Length(), v.Payload())`. A positional constructor fails to build where a call leaves
  an element out, which a keyed literal did not. `New{Codec}()`, which a codec with declared flag defaults has,
  and the zero value `pkg.Frame{}` still make a value.
- `EncodeSource(src, w)` of the codec's package encodes any value that presents the codec's elements, which
  `{Codec}Source`, an interface of one method for each element, names: `*{Codec}` is one, and so is any type of
  yours with those methods. `Encode` and `EncodeToBytes` keep their signatures.
- A parent, a procedure, a validator, a collection and an algorithm that this generator writes read such a codec
  through its methods too, and a procedure that assigns one of its elements makes the value again by
  `Make{Codec}`. A value compares with `==` as before.

## A printed Go codec holds a byte string or a text to its bound, and derives its length (ADR 0081 step 4)

Landing: the commit that adds this section; every Go tree is regenerated after it. It moves the positional codecs
that also hold byte strings and texts, each always there and written to the end of the frame or by a length, whose
every derived element is the length of one of them, held in a field of its own that the length fits (the codecs
`sce_build::go_codec_printed_file` answers `Some(true)` for: `keyexpr_entry`, `codec_length_ref`, `codec_tail` and
the record of a broadcast log among them). Every other Go codec is unchanged.

- A byte string is a `codec.Bytes[B]` and a text a `codec.Text[B]` (`backends/go/forge-runtime/codec/bounded.go`),
  where `B` is the bound type the codec's package names for the element, `{Codec}{Element}Bound`. Make one with
  `codec.MakeBytes[pkg.FramePayloadBound](b)` or `codec.MakeText[pkg.FrameNameBound](s)`, which return the value
  and an error: `codec.ErrLengthOutOfRange` for bytes outside the bound, and for a text `codec.ErrInvalidUTF8`
  where it is not well-formed UTF-8. Hand the value to `Make{Codec}`. Read the bytes with `.Bytes()` and the
  string with `.String()`: `frame.Payload` is `frame.Payload().Bytes()`. The zero value of either holds the fewest
  bytes its bound admits, zeros or NULs.
- The encode no longer refuses a value past its bound, since no such value can be made: a test that held
  `EncodeToBytes` to `codec.ErrLengthOutOfRange` holds `codec.MakeBytes` to it instead, and a codec whose plan
  refuses nothing else has `EncodeToBytes() []byte`.
- A length that counts one byte string or text is no element: the value has no field, method or constructor
  parameter for it, and the encode derives it from the bytes. `&pkg.Frame{MsgId: 1, Len: 2, Payload: p}` is
  `pkg.MakeFrame(1, payload)` where `payload` is the bounded value of `p`. A read of the length is a read of the
  bytes: `frame.Len` is `frame.Payload().Len()`.
- An algorithm that this generator writes over a collection of such elements reads a text element as its string,
  `[]byte(entry.Pattern().String())` where it read `[]byte(entry.Pattern)`.

## A printed Go codec holds a gated element as its optional type, derives its flag, and returns its refusals (ADR 0081 step 4)

Landing: the commit that adds this section; every Go tree and the Go round-trip tree
(`backends/go/forge-runtime/round_trip/generate.sh`) are regenerated after it. It moves the positional codecs that
also hold elements a gate on a flag of their own carriers or on a flag input decides, lengths the value states while
their content is absent, lengths several byte strings share or a flag of a carrier holds, and an encode that refuses
what its totality names (`codec_present_if_basic`, `codec_present_if_checked`, `codec_present_if_string`,
`codec_present_if_tail` and `codec_length_shared` among them). A codec with a group, a body, a list, a variant or an
input its value says is unchanged.

- A gated element is the runtime's `optional.Of` of what the value presents: `optional.Of[uint16]`, or
  `optional.Of[codec.Bytes[B]]` for a gated byte string. `&pkg.Frame{Flags: f, Seq: optional.Some(uint16(7))}` is
  `pkg.MakeFrame(f, optional.Some(uint16(7)))`, and `frame.Seq` is `frame.Seq()`. A gated byte string or text is
  made by `codec.MakeOptionalBytes[B]` or `codec.MakeOptionalText[B]` over the optional slice or string, which
  answers absent for absent and `codec.MakeBytes`'s error where the value is there; `codec.OptionalBytes` and
  `codec.OptionalText` read one back as the optional slice or string.
- The flag a gated element's presence says is derived: the encode sets or clears it from whether the element is
  there, whatever the carrier the value presents says. A test that set `Flags: 0x01` beside a present element can
  leave the bit out; the decode still presents the carrier as the wire held it.
- A length gated beside its content is no element, as a length always there was in the second landing. A length on
  the wire whether or not its content is there is an `optional.Of` of its number: absent where the encode derives it
  from the content, or the number the value states where the content is absent; a stated number beside content
  that disagrees with it is refused.
- An encode that can refuse (a codec that states `sce:encode-may-fail`) returns the runtime's sentinel before its
  first byte: `codec.ErrPresentIfMismatch` for an element a gate it cannot derive disagrees with,
  `codec.ErrInconsistentSource` (new in `backends/go/forge-runtime/codec/codec.go`) for two byte strings that
  share one length and differ in it, and `codec.ErrLengthOutOfRange` for a length past its field or flag. Compare
  with `errors.Is`. `EncodeToBytes` then returns `([]byte, error)`.
- A flag input the value does not say is a parameter of `EncodeSource` after the sink, as of the decode after the
  cursor: `pkg.EncodeSource(src, w, a)`.
- A procedure that assigns a byte string or a text of a printed codec makes its bounded value first, and raises
  `error.execution` where the bound refuses it; an assign to a length the encode derives is refused when the
  procedure is generated, as the value holds no such element. A validator reads such a length as the encode
  derives it, from the bytes it counts.

## A printed Go codec answers a derived number by a method, and holds a body as its source (ADR 0081 step 4)

Landing: the commits that add this section; every Go tree and the Go round-trip tree are regenerated after them. They
move the positional codecs that also hold a body of a codec the Go backend prints, handed each flag input it does not
say from a carrier or an input of the codec's own, and a length that counts the bytes of that body
(`codec_encoded_length_checked` among them). A codec with a group, a list, a variant or an input its value says is
unchanged.

- Every number a printed codec's encode derives into a field is answered by a method of the value, `Wire{Field}()`,
  as the frame carries it: `frame.WireLen()` where the second landing read `uint8(frame.Payload().Len())`. A length
  gated beside its content answers `optional.Of` of the number, absent where the content is; a length the value
  states while its content is absent answers the number the content gives where it is there, and what the value
  states where it is not (`frame.SpanLen()` still answers what the value states). A value whose measures disagree
  has no frame; the method answers the first measure. A number that counts a body handed a flag input of the
  codec's own has no such method, as the value does not hold the input.
- A body is presented, held and made as its codec's source interface, `pkg.{Body}Source`:
  `parent.MakeParent(tag, &body)` where `body` is a `pkg.Body`, or any other value with the body's methods. The
  decode holds the body it read; the zero value presents the body's zero value. A copy of a value shares the body
  its source points to, as a Go interface does.
- An encode over a body whose encode can refuse returns that body's refusal before its first byte: the body is
  first encoded over `codec.CountingSink` (new in `backends/go/forge-runtime/codec/codec.go`), a sink that counts
  and keeps nothing, which also gives the length that counts the body.
- An algorithm that this generator writes over a collection of printed elements reads each field as the element's
  codec presents it: a gated byte string as `codec.OptionalBytes(entry.Payload())`, a derived length by its
  `Wire{Field}()` method.

## A printed Go codec holds a list to its bound as a codec.List and derives its count (ADR 0081 step 4)

Landing: the commits that add this section; every Go tree and the Go round-trip tree are regenerated after them.
They move the positional codecs that also hold a list, or a chain that ends with its scope, of entries of a codec
the Go backend prints, held to no law, and the count of its entries (`codec_declared_bounds` and
`codec_tlv_chain_basic` among them). A chain that sets its entries' flag or hands an entry what the one before it
was, and a codec with a group, a variant or an input its value says, are unchanged.

- The Go modules move to `go 1.23`: a list is read through `iter.Seq`, which a `for ... range` over a function
  walks. A module that builds a generated Go codec declares `go 1.23` or later.
- A list is a `codec.List[B, E]` (`backends/go/forge-runtime/codec/list.go`), where `B` is the bound type the
  codec's package names for it, `{Codec}{Element}Bound`, and `E` is the entries' codec's source interface. Make one
  with `codec.MakeList[pkg.FrameItemsBound](entries)`, which returns `codec.ErrTooManyElements` for more entries
  than the bound's most and `codec.ErrLengthOutOfRange` for fewer than its least; a slice of values becomes their
  sources by `codec.SourcesOf(values, func(e *item.Item) item.ItemSource { return e })`. Read the entries with
  `for e := range frame.Items().All()` and their number with `frame.Items().Len()`: `frame.Items[i].Seq` is read
  through the sequence, each entry by its methods.
- The count of a list is no element: `&pkg.Frame{Count: 2, Items: xs}` is `pkg.MakeFrame(list)`, and the frame
  carries `frame.WireCount()`.
- An encode over a list whose entries' encode can refuse returns that refusal before its first byte.

## A printed Go codec counts a body handed a derived flag or an input of its own (ADR 0081 step 4)

Landing: the commits that add this section; every Go tree is regenerated after them. They move the positional
codecs that also count the frame of a body handed a flag the encode derives, or a flag input of the codec's own.
No document of the catalog has either shape, so no generated codec of the catalog changes.

- The encode counts such a body once it has folded every derived flag into its carrier, so the length agrees
  with the body it writes.
- A length counting a body handed a flag input of the codec's own is answered by a method that takes the input,
  as `EncodeSource` does: `frame.WireSize(marker)`. A validator, a procedure or an algorithm is not offered the
  number as a member of the value, as it does not hold the input; an expression that reads it is refused when it
  is generated, where the template's value had answered the number it held.
- A carrier whose flag such a body is handed is answered as the frame carries it by `Wire{Carrier}()`, beside the
  bits the value presents (`frame.Flags()`).

## A printed Go codec takes the flags a parent sets in its Overrides, and a chain sets its entries' end flag (ADR 0081 step 4)

Landing: the commits that add this section; every Go tree and the Go round-trip tree are regenerated after them.
They move the positional codecs that also hold a chain that ends on its entries' flag or hands each entry what the
entry before it was (`codec_chain_depth_plain` and `codec_chain_handed` among them), and change the encode of every
printed codec whose value presents a one-bit flag of a fixed carrier. A chain that holds a bare entry's place or a
list held to a law, and a codec with a group, a variant or an input its value says, are unchanged.

- A codec whose value presents a one-bit flag of a fixed carrier has `{Codec}Overrides`, one `optional.Of[bool]`
  field for each such flag (`HeaderZ` for the `Z` flag of `header`), and
  `EncodeSourceOverriding(src, w, inputs.., overrides)`, which writes each flag the struct sets in place of the one
  the source presents. `EncodeSource` and `Encode` are unchanged and set none.
- A chain that ends on its entries' flag sets it on every entry but the last: the entries a value holds no longer
  state it, and an entry's own `Z` is written only where the entry is written alone.
- A chain that hands each entry what the one before it was computes it from the entries' identifiers; a caller
  hands the entry codec nothing for that input.

## A printed Go codec holds the arm of its variant as one arm type, and derives its tag (ADR 0081 step 4)

Landing: the commits that add this section; every Go tree, the Go goldens and the Go round-trip tree are
regenerated after them. They move the positional codecs that also hold a variant whose arms are codecs the Go
backend prints, in any of its shapes (a tag of its own in a field or a flag, a peek byte, a tag the caller hands,
an arm under a build feature), and a parent whose carrier holds the tag of an embedded body's variant
(`codec_variant_dispatch`, `codec_source_leaf`, `codec_source_parent_tag`, the broadcast-log choice among them). A
variant whose arms say a flag input, or are held to an input the parent checks, is unchanged.

- The variant is no struct of one pointer per arm: `frame.Body` is `frame.Body()`, a value of the interface
  `{Codec}Variant`, which only the codec's arm types satisfy. Each arm is `{Codec}Variant{Arm}`, made by
  `Make{Codec}Variant{Arm}(body)` of any source of its codec and read by `arm.Body()`; the catch-all is
  `{Codec}VariantDefault`, made by `Make{Codec}VariantDefault(tag, body)`. Read the arm with a type switch:
  `switch arm := frame.Body().(type) { case pkg.FrameVariantPing: ... }` where `frame.Body.Ping != nil` was read.
- `Make{Codec}` takes the arm last: `pkg.Frame{Body: pkg.FrameVariant{Ping: &ping}}` is
  `pkg.MakeFrame(pkg.MakeFrameVariantPing(&ping))`. A value that holds no arm, as the zero value, presents the
  arm marked `default="true"`, its codec's value made by default.
- The catch-all's tag is a `{Codec}UnknownTag`, made by `Make{Codec}UnknownTag(tag)`, which answers `false` for a
  tag an arm names or the tag's bits do not hold (docs/adr/0065 §6 R3); read it by `arm.Tag().Value()`. The
  `Default.Tag` a value stated is no longer a number any arm could name.
- A tag of the codec's own is no element: the encode derives it from the arm, and the frame carries
  `frame.WireTag()` (named by the tag field). A variant whose caller hands the decode its tag still answers
  `frame.Tag()`, now from the arm type it holds.
- A parent's flag that holds the tag of an embedded body's arm is derived from the body, in place of the bits the
  value presents, as before.

## A printed Go codec holds a group of fields one gate decides whole (ADR 0081 step 4)

Landing: the commits that add this section; every Go tree, the Go goldens and the Go round-trip tree are
regenerated after them. They move the positional codecs that also hold a group of fields one flag of the codec's
own, or a disjunction of such flags, decides (`codec_group_enum` and `codec_repeat_unconditional_count` among them).
A group an input or a chain's entries decide is unchanged.

- The members of a group are no fields of the value: `frame.State` and `frame.Attempts` are read through
  `frame.FlagsHasSession()`, an `optional.Of[pkg.FrameFlagsHasSession]` where the flag may leave them out, whose
  arm presents each member by its method (`arm.Attempts()`). A group of several arms is an interface only its arm
  types satisfy, `{Group}{Arm}` (`FrameFlagsWantsAOrWantsBWantsA`), read by a type switch.
- Make a group by its arm's constructor, `pkg.MakeFrameFlagsHasSession(state, attempts)`, and hand it to
  `Make{Codec}` where its first member is declared; the flags that decide it are derived from it.
- Two lists of one count are one `codec.Aligned[F, S]` in the arm that holds both, made by
  `codec.MakeAligned(first, second)`, which answers `codec.ErrInconsistentSource` for lists of different lengths,
  as `codec.MakeBytes` answers the kind that refuses a byte string; read them by
  `pair.First()` and `pair.Second()`.
- A validator, a procedure or an algorithm does not name a member of a group alone; an expression that does is
  refused when it is generated.

## A Kotlin broadcast log's unreadable entry holds the kind that refused it (ADR 0099, amendment of 2026-11-16)

Landing: the commit that adds this section. No generated tree is committed for a Kotlin broadcast log; a consumer
regenerates its logs.

- A generated broadcast log's `<Log>Read.Unreadable` is `Unreadable(seq, error: CodecError)`, where it was
  `Unreadable(seq, why: String)` with the kind inside a message. `error` is `CodecError.LengthOutOfRange` for a
  stored length past `MAX_ENCODED_BYTES` and the element decode's kind otherwise, as a C++ log's `<Log>Malformed`
  holds it. Code that read `unreadable.why` matches `unreadable.error`.

## A CBOR codec entry holds any value type, states its bound in its type, and names its refusal (ADR 0101)

Landing: the commits that add this section; the Mesh trees, the Swift test tree and the Go round-trip tree are
regenerated after them. A consumer regenerates every CBOR codec it owns.

- A decode that `CborMalformed` refused for a reason other than a malformed head now answers the kind that names
  it. Every runtime has four new kinds: `CborWrongType` (an item of a major type, simple value or tag its place
  does not take, a key of the wrong major type among them), `CborDuplicateKey` (a declared key given twice),
  `CborUnknownVariant` (a union's key names no case) and `CborUnionEntries` (a union's map holds no entry or more
  than one). Rust and Kotlin spell them `CodecError::CborWrongType` and `CodecError.CborWrongType`, C++
  `CodecError::CborWrongType`, Go `codec.ErrCborWrongType`, Python `CborWrongType`, Swift `.cborWrongType`, C11
  `SCE_FORGE_CODEC_CBOR_WRONG_TYPE`, and the other three alike. `CborMalformed` is left to an item that is not
  well-formed CBOR or is of indefinite length. A `match` or `switch` over the codec error that must be exhaustive
  names the four, and code that tested for `CborMalformed` to catch a duplicate key or a wrong type tests for the
  kind that names it. In the conformance reference (`tests/forge/conformance/numerical_reference.json`), a refusal
  of those reasons is spelled `cbor-duplicate-key` or `cbor-wrong-type`.
- A CBOR entry's `sce:type` takes any type of the language: signed integers, floats, enums, records, lists,
  `optional<T>` and `union:<alias>` (with `<sce:import kind="union">`). A backend whose generator does not lower
  such an entry yet refuses the document by name when it generates; `check -l <language>` says which. A text, byte
  string or list at any depth
  states its bound in its type (`string[64]`, `bytes[32]`, `list<record:R>[2]`), and a text or byte string with no
  bound is refused (`validation/attribute-rule-violated`); bound each one. A byte string's exact `sce:length` is
  its bound and stays as it is written.
- `sce:max-size` on a top-level text or byte string entry is still read as the bracket of its type, and `check`
  reports it as `validation/bound-attribute-superseded`. `sce-codegen bound-spelling <document>` prints the
  document with each such bound moved into its type, and the rewritten document generates the same code. A codec's
  input frame (`sce:direction="in"`) takes no `sce:max-size`.

## A signed field is read as its signed type, and a field narrower than its type is extended into it (ADR 0095, amendments of 2026-11-19)

Landing: the commits that add this section. No committed tree holds a signed binary codec field or a whole field
narrower than its type, so none is regenerated; a consumer regenerates the codecs it owns that hold one.

- A signed field (`int8` to `int64`) decodes to its signed value on every backend. Before, Rust and Go read its
  bytes as the unsigned word and did not compile; C11 and C++ compiled through an implicit conversion; Python read
  an enum of a signed carrier as the unsigned byte (255 for -1), which a closed enum refused. Code that worked
  around an unsigned value (a cast back, a `- 256`) drops the workaround.
- A whole field of `N` bits whose type is wider (an `int32` of 24 bits, a `uint16` of 8) holds the number of its
  bits in its type: zero-extended where the type is unsigned, sign-extended from bit `N - 1` where it is signed. The
  encode writes the low `N` bits. Before, Rust, Kotlin and Go did not compile such a field of one byte, every lane
  but Python read a signed one as non-negative, and Swift refused a signed one by name; it now lowers it.
- A Kotlin fixed field of more than four bytes is folded in `Long`, where it was shifted as `Int` and read wrong
  past bit 31.
- A field narrower than its bytes (`sce:bit-size` below a whole byte) of an enum whose carrier is signed is refused
  with `validation/attribute-rule-violated`, as a signed integer there already was: such a field holds an unsigned
  number of its bits. Give the enum an unsigned carrier.
- The printed Python decode hands a field its number directly; `BoundedInt.from_wire` stays in the runtime for code
  that calls it, and no printed codec does.

## A CBOR codec writes an enum of a signed carrier as the integer it is, and its size is its largest encoding (ADR 0101 step 2)

Landing: the commits that add this section. No committed tree holds a CBOR enum of a signed carrier or reads a CBOR
`<NAME>_MAX_BYTES`, so none is regenerated; a consumer regenerates the CBOR codecs it owns.

- An enum entry whose carrier is signed (`int8` to `int64`) is written as the CBOR integer of its value on every
  backend, a negative one as major type 1, and read back within its carrier. Before, its encode refused a negative
  value (`CborOutOfRange`), so a codec holding one declared `sce:encode-may-fail="true"`; that encode now refuses
  nothing, and a codec whose only refusal it was is refused for declaring it (ADR 0065 §3). Remove the attribute,
  and code that handled the encode's refusal for such a value drops it.
- `<NAME>_MAX_BYTES` of a CBOR codec is the size of its largest encoding (docs/adr/0101, section 4.1), where it
  counted every integer and enum entry at 9 bytes: an enum or narrow integer counts the longest head its values
  take. It narrows, so a buffer sized by it stays large enough, and one sized by an earlier value is larger than it
  needs. The C11 broadcast log's slot follows it.

## A Mesh core keys its duplicate windows by the link, and an https server bounds what a client may cost (ADR 0109, D1 and D2)

Landing: the commits that add this section; the Rust Mesh tree (`backends/rust/mesh/src/generated_rate`) is
generated by `regen-mesh-rust`. A consumer regenerates its Mesh peer tables and its C++ routers.

- The inbound half of a host core takes the link an envelope arrived on, and keeps one duplicate window per link
  rather than per `source` the envelope writes (SCE_MESH.md section 10.5): Rust `Inbound::admit(link, bytes,
  delivery, now_ms)`, Kotlin `Inbound.admit(link, bytes, delivery, nowMs)`, Swift `Inbound.admit(link:_:delivery:
  nowMs:)`. A host that calls it directly passes the name of the link it admitted the bytes from; a host that goes
  through `Router::receive` changes nothing. `DedupWindowOverflow` names the link. The C++ `DedupRouterT` is
  built with the most senders it keeps a window for, `DedupRouterT<N>{max_senders}`, and has no default
  constructor; `admitWithSignal` answers `DedupResult::SenderRefused` for a source past that bound, and a `switch`
  over `DedupResult` that must be exhaustive names it. The generated router passes the deployment's bound.
- The Rust https server's `ServerSettings` has new fields: `max_clients`, `max_response_bytes`,
  `handshake_timeout`, `header_timeout`, `body_timeout`, `max_connections`, `max_connections_per_address`,
  `rates` (`EdgeRates`) and `trusted_proxies`. A struct literal that names every field ends with
  `..ServerSettings::default()`. `HttpsServer::epoch()` is `epoch_of(client)`, an `Option`, since each client's
  mailbox now has its own incarnation and an absent client has none; `serve_accepted` takes the connection's
  remote address, which the per-address bounds and limiters count by. The peer table's `PeerLink::HttpsAccept`
  carries `max_clients`, `max_response_bytes`, `rate` and `trusted_proxies`, and `Sessions` carries `max_live`
  and `max_inbox`; a generated table has them, and one written by hand adds them (`EdgeRates::DEFAULT` for
  deploy.yaml's default limiters, `EdgeRates::NONE` for none).

## A printed C++ CBOR map lends a list, a record and a union in the type a schema unit holds it in (ADR 0101 step 4b)

Landing: the commits that add this section; the C++ Mesh envelope (`sce/src/mesh/generated/envelope.h`) is
regenerated after them. A consumer regenerates the C++ CBOR codecs it owns.

- A list entry, a list of records among them, is `value.<entry>()`, a `const ::SCE::Forge::OwnedList<T, N>&` (or a
  `const std::optional<...>&` where it may be absent), where a list of records was a
  `::SCE::Forge::List<<Schema>Payload, N>` view. The value is made by its constructor with a list made by
  `OwnedList<T, N>::make(std::vector<T>)`, which refuses more than `N` elements and owns them, so no vector has to
  outlive the call; a `decltype` of the accessor is a reference, which `std::decay_t` takes off.
- A record entry is its schema's `<Schema>Payload` and a union entry the struct of its union's unit, each lent the
  same way; a signed integer is `int8_t` to `int64_t` and a float `float` or `double`, presented by value. A text or
  byte string entry keeps its `Text<N>` or `Bytes<N>` view.
- The functions that read and write a record are the static members of the codec's `Composites` struct, named for
  the record's document (`decode_record_<document>`), where they were `Records::decode_record_<alias>`.

## A Mesh library is taken from a release, or from a commit with the generator (ADR 0097 §7)

Landing: the commit that adds this section. Nothing a consumer compiles changes in it; it says how to take the Mesh
libraries before their generated trees leave version control (ADR 0097, landing 7), so that a consumer moves before
that landing rather than at it.

- **What moves.** The generated part of each Mesh library (`backends/rust/mesh/src/generated`,
  `backends/kotlin/mesh/src/commonMain/kotlin/generated`, `backends/swift/mesh/Sources/SceMesh/Generated`,
  `backends/swift/mesh-wss/Tests/SceMeshWssTests/Generated`, `sce/src/mesh/generated`) was committed when this
  section was written and becomes a build output: written by the build from the trees `tools/codegen/trees/mesh-*.toml`
  declare, and not in a checkout of a commit. "A Mesh library's generated part is not in a commit" below says which
  have moved.
- **A release.** A tag `v<major>.<minor>.<patch>` on `main` publishes, as that tag's release, one source archive
  per package (`sce-rust-mesh`, `sce-kotlin-mesh`, `SceMesh`, `SceMeshWss`, `sce-cpp`;
  `tools/codegen/release.toml`), each with its generated trees materialized inside it and a
  `generated-provenance.json` at its root. A consumer that takes a release needs no generator and no Rust
  toolchain.
- **A release commit, for Go and SwiftPM.** Both resolve source by a tag, so the release also writes a child of the
  tagged commit that adds the materialized trees, tagged `release/v<version>` (and `<dir>/v<version>` for a Go
  module whose path is this repository's). Pin that tag where you pinned a commit: a submodule or a vendored
  checkout at `release/v<version>` builds as a checkout of today's `main` does, trees included. SwiftPM resolves a
  package by URL only from a repository whose root holds `Package.swift`, which this one does not, so a Swift
  consumer takes the release commit as a submodule and names the package by path
  (`.package(path: "vendor/sce/backends/swift/mesh")`), as it names a commit today. The release commit is never
  merged back, so `main`'s history does not hold it.
- **A commit pin stays supported.** A consumer that pins a commit of `main` keeps doing so once the trees leave.
  The Rust crate then writes its generated part in its build script, with `sce-build` as a build-dependency, as
  `backends/rust/tests/build.rs` does today; the Kotlin, Swift and C++ libraries call the generator,
  `sce-codegen materialize <tree> --into <checkout>`, which the consumer then needs on its machine (`cargo build
  --bin sce-codegen --features cli -p sce-build`).
  The consumer's checkout holds none of the generator's sources, and needs none: the generator it links names itself
  by what it carries and its runs read the templates and schemas compiled into it (ADR 0097, amendment of
  2026-11-29), so the build script's `materialize_trees` and `sce-codegen materialize` both work in that checkout.
- **Checking a release.** Each tree in `generated-provenance.json` names the generator (`generator.source`, the
  digest of its source closure), every action by its REAPI key with the Merkle roots of what it read and wrote, the
  digest of every file it read, and `output_tree`, the Merkle root of the files as written (SHA-256, written
  `<hex>/<size>`). From a checkout of the released commit, `sce-codegen materialize <tree> --into <dir>
  --provenance <file>` writes the same record, and equal `output_tree` values mean equal files.

## An HTTPS server keeps its pins in a credential store, and compares them in one place (ADR 0109 D3)

Landing: the commits that add this section. No generated tree changes; a consumer that builds an `https` server of
`sce-rust-mesh` changes the program that builds its authenticator.

- `sce_rust_mesh::https::server::PinStore` is the credential contract of `sce-rust-session-store` (re-exported under
  the same path) and every method answers a `Result<_, Failure>`: `pinned(name)` answers
  `Result<Option<[u8; 32]>, Failure>`; `pin(name, &digest)` takes the digest by reference and answers the digest the
  name is pinned to afterwards, which the server compares with the one presented, instead of a `bool`; and
  `unpin(name)` is new. A `PinStore` of the consumer's own implements the three, and compares no secret itself.
- `MemoryPins` is gone: `MemoryCredentials` (re-exported beside `PinStore`) is the store in memory, and
  `sce_rust_session_store::SqliteStore`, the session store's file, is a `PinStore` that keeps the pins across a
  restart. Write `Authenticator::Install(Arc::new(MemoryCredentials::new()))` where the program wrote
  `Authenticator::Install(Arc::new(MemoryPins::default()))`.
- A pin store that fails is answered `503` with `Retry-After`, as load shed, where nothing could fail before.
- `Authenticator::stored_tokens(StoredTokens::new(store))` is the `bearer` check over the tokens a host issued into
  a credential store (`sce-host-credential-issue`, docs/SCE_HOST_FEATURES.md section 14). A `BearerCheck` closure of
  the program's own is still taken as before, and compares its secret with `sce_rust_crypto::equal::same_secret`.

## A printed C11 codec is a source by a table of its elements, and encodes over any source (ADR 0081 step 4)

Landing: the commit that adds this section; every C11 tree is regenerated after it. It moves the positional codecs
whose elements are integers, flag sets and enums, each always there, of which the encode derives nothing, that take
no flag input and whose encode refuses nothing (the codecs `sce_build::c11_codec_printed_file` answers `Some(true)`
for). Every other C11 codec is unchanged.

- Nothing a consumer wrote stops compiling or changes: `{codec}_t` and its members, `{codec}_decode`,
  `{codec}_encode` and `{codec}_encode_to_buf` are as they were, and `{codec}_encode` writes the same bytes.
- The header gains the codec's source interface. `{codec}_source_t` is a table of one function for each element
  the value presents, `T (*element)(const void *ctx)`, in declaration order; `{codec}_encode_source(src, ctx, w)`
  encodes whatever the table presents over `ctx`; `{codec}_value_source()` answers the table that presents a
  `const {codec}_t *`, and `{codec}_encode(&v, w)` is `{codec}_encode_source({codec}_value_source(), &v, w)`.
- A record of your own layout that holds a frame's elements no longer has to be copied into `{codec}_t` to be
  encoded: write a reader for each element, put them in a `static const {codec}_source_t` (it costs no RAM), and
  pass the record as `ctx`. The encode answers `SCE_FORGE_CODEC_BUFFER_OVERFLOW` where the writer has no room
  left, and nothing else.
- The header declares `{codec}_value_<element>` (the value's readers) and `{codec}_value_source`; a function or a
  macro of yours by one of those names now collides with it.

## A printed C11 codec derives its byte strings' lengths, and presents each byte string as a bounded view (ADR 0081 step 4)

Landing: the commit that adds this section; every C11 tree is regenerated after it. The printed set grows by the
positional codecs that also hold byte strings and texts, each always there, whose every derived element is the
length of one of them in a field of its own (`sce_build::c11_codec_printed_file` answers `Some(true)`).

- A length the encode derives is no longer a member of `{codec}_t`: `msg.len` is gone, and `decode` sets none.
  Delete each `msg.len = ...;` and set the byte string's own `msg.payload_len`, as before; read `msg.payload_len`
  where you read the length. Where the length's field was named `payload_len`, the member stays and is the byte
  string's own length, now a `size_t`.
- `{codec}_encode` writes the length of the bytes it writes, less or more what `sce:length-arith` says, so a value
  whose length member disagreed with its bytes, which wrote a frame no decode reads back as the value, now writes
  the bytes it holds. It refuses, before the first byte, a byte string or text whose length is outside its bound
  (`SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE`, now also below a least, such as the one byte a `-1` arithmetic needs) and
  a text no UTF-8 holds (`SCE_FORGE_CODEC_INVALID_UTF8`).
- A source presents a byte string as `{codec}_{element}_bytes_t` and a text as `{codec}_{element}_text_t`, a
  `{ data, len }` view of bytes it does not own. Make one with `{codec}_{element}_bytes_make(&view, data, len)`
  (or `_text_make`), which answers `SCE_FORGE_CODEC_OK` or the refusal of a length outside the bound or of a text
  no UTF-8 holds; the encode over a source then refuses nothing of it.

## A printed C11 codec of a streamed layout derives the lengths it carries (ADR 0081 step 4)

Landing: the commit that adds this section; every C11 tree is regenerated after it. The printed set grows by the
streamed codecs that hold byte strings and texts, each always there, and carry each one's length in a fixed field
or a variable-length integer of its own (`codec_zenoh_locator`, `codec_fixed_after_lengthref`, `codec_zenoh_frame`
among the resources; `sce_build::c11_codec_printed_file` answers `Some(true)`).

- What the section above says of a positional codec now holds of these: the length the encode derives is no member
  of `{codec}_t` (`msg.value_len`, `msg.len` and the like are gone, and `decode` sets none), and the byte string's
  own `size_t` length member is the one to set and read. Where the length's field was named as that member
  (`locator_len` beside `locator`), the member stays and is the text's own length.
- A view's maker refuses the same lengths as before; it is now spelled through `sce_forge_length_within_bound`, so
  a header compiled for a target with a 32-bit `size_t` raises no `-Wtype-limits` warning on a bound of 2^32 - 1.

## A printed C11 codec derives a gated element's flag and length from whether it is there (ADR 0081 step 4)

Landing: the commit that adds this section; every C11 tree is regenerated after it. The printed set grows by the
codecs whose elements a gate of a carrier's flags decides, each gated element said by one presence flag
(`codec_present_if_basic`, `codec_present_if_vle`, `codec_present_if_tail`, `codec_present_if_string` among the
resources; `sce_build::c11_codec_printed_file` answers `Some(true)`).

- `{codec}_encode` sets a presence flag exactly where the element it gates is `present`, whatever the carrier
  member holds in that bit. A value that held the flag clear with the element present, which wrote the element's
  bytes under a clear flag and so a frame no decode reads back as the value, now writes the flag set. Set
  `present` (or leave it false); the flag follows. The carrier's other bits are written as the value holds them.
- A length gated beside its content is no member of `{codec}_t` (`msg.text_len` is gone): the encode writes the
  content's own length where it is there, and the decode sets none. Read `msg.text.value.len`.
- A gated byte string or text whose length is past its bound is refused only where it is `present`.
- A source presents a gated byte string as `{codec}_{element}_bytes_optional_t` (or `_text_optional_t`), made by
  `{codec}_{element}_bytes_optional_some(view)` and `_none()`, and a gated number as the `sce_optional_<type>_t` the
  struct holds it in.

## A printed C11 codec presents a body as its codec's source, and counts its encoded length (ADR 0081 step 4)

Landing: the commit that adds this section; every C11 tree is regenerated after it, against the C runtime's
`sce/forge/codec.h` of the same landing. The printed set grows by the codecs that hold bodies of printed codecs, and
derive a body's encoded length (`codec_embed_basic`, `codec_zenoh_timestamp_ext` among the resources;
`sce_build::c11_codec_printed_file` answers `Some(true)`).

- An encoded length is no member of `{codec}_t` (`msg.ext_size` is gone): the encode counts what the body's encode
  writes, and the decode sets none. A value whose length member disagreed with its body now writes the body's own
  length.
- `{codec}_encode` refuses, before the first byte, a body whose arrays are past their bounds or whose text no
  UTF-8 holds, as the body's own encode does. The check is `{codec}_check_value(&msg)`, which you may call yourself.
- Every printed header includes `sce/forge/optional.h` and declares `{codec}_source_ref_t`, `{ table, ctx }`, and
  `{codec}_source_ref_optional_t`; a source of your own presents a body as `{ body_value_source(), &body }`, or as
  a pair over a record of your own with a table of your own. A name of yours that collides with one of these, or
  with `{codec}_check_value`, now collides with the header.
- The runtime gains `sce_forge_writer_init_counting()`, a writer that stores nothing and counts. A writer of yours
  built by hand with a `NULL` buffer and room past zero now counts instead of writing through a null pointer.

## A printed C11 codec states a length where its content is absent, and refuses what it cannot carry (ADR 0081 step 4)

Landing: the commit that adds this section; every C11 tree is regenerated after it, against the C runtime's
`sce/forge/codec.h` of the same landing, which names `SCE_FORGE_CODEC_INCONSISTENT_SOURCE`. The printed set grows by
the codecs whose encode can refuse a value for a number it derives or a body it holds (`codec_length_shared`,
`codec_length_stated`, `codec_encoded_length_checked` among the resources; `sce_build::c11_codec_printed_file`
answers `Some(true)`).

- A length that several byte strings, texts or bodies share is no member of `{codec}_t`; the encode takes it from
  the first one there and answers `SCE_FORGE_CODEC_INCONSISTENT_SOURCE`, writing nothing, where another says
  another number. A value that held the length and two contents of different lengths, which wrote a frame no
  decode reads back as the value, is now refused.
- A length of gated content the value states while that content is absent (`span_len` beside two gated byte
  strings) is the member `sce_optional_<type>_t span_len`, not a number. Set `span_len.present` and `.value` only
  where no content is there; where content is there, leave it absent, or state the number the content says, as
  any other is refused with `SCE_FORGE_CODEC_INCONSISTENT_SOURCE`. The decode answers it present exactly where no
  content was on the wire.
- A number its field may not hold (an encoded length in a 16-bit field) is refused with
  `SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE` before the first byte, where the template's encode wrote its low bits.
- A codec that holds a body whose encode can refuse returns that body's refusal before its own first byte: the
  encode over a source counts the frame by `{codec}_write_source` first, then writes it. `{codec}_write_source`
  is a new name in the header; one of yours of that name now collides with it. Test the status `{codec}_encode`
  returns: a refusing codec's encode now answers more than the two statuses it answered.

## A printed C11 codec walks a list where it is held, and derives its count (ADR 0081 step 4)

Landing: the commit that adds this section; every C11 tree is regenerated after it, against the C runtime's
`sce/forge/codec.h` of the same landing, which declares `sce_forge_walk_t`. The printed set grows by the codecs that
hold lists, and chains that end with their scope, of printed codecs handed no flag input and held to no law
(`codec_repeat_basic`, `codec_repeat_present_if_basic`, `codec_tlv_chain_basic`, `codec_nested_parent`,
`codec_origin_envelope` among the resources; `sce_build::c11_codec_printed_file` answers `Some(true)`).

- A count of a list is no member of `{codec}_t` (`msg.num_frags` is gone): the encode counts the entries, and the
  decode reads the count into a local and sets the array's `{list}_len`, as before. Set `{list}_len` alone; a value
  that held a count other than its entries now writes the count of its entries.
- `{codec}_encode` refuses, before the first byte, a list whose `{list}_len` is past the most its list holds
  (`SCE_FORGE_CODEC_TOO_MANY_ELEMENTS`) and an entry its own codec refuses, by `{entry}_check_value` of each.
- A source presents a list as `{codec}_{list}_list_t`, `{ walk, ctx, entry, count }`, made by
  `{codec}_{list}_list_make(&list, walk, ctx, entry_table)`. The walk is a `static const sce_forge_walk_t` of yours,
  a begin and next pair: `begin(ctx)` answers the first entry and `next(ctx, entry)` the one after, each as the
  context `entry_table` reads an entry of the entry codec off, or `NULL` past the last. An array, a linked list or
  any store of yours is encoded where it is held, with no copy; the maker walks it once, counts it and answers
  `SCE_FORGE_CODEC_TOO_MANY_ELEMENTS` past the list's most, so a walk that never ends is refused there. A gated list
  is presented as `{codec}_{list}_list_optional_t`.
- The header gains `{codec}_value_{list}_begin` and `{codec}_value_{list}_next`, the walk of the value's own array;
  a name of yours that collides with one of them, or with `{codec}_{list}_list_make`, now collides with the header.

## A printed C11 codec takes the flags a parent sets, and a chain sets the flag its entries end on (ADR 0081 step 4)

Landing: the commit that adds this section; every C11 tree is regenerated after it. The printed set grows by the codecs
whose one-bit flags a value presents (`codec_flags_basic`, `codec_chain_depth_entry` among the resources), and by
the chains closed by an entry flag of printed entries (`codec_chain_depth_plain`, `codec_chain_depth_gated`).

- A codec with one-bit flags declares `{codec}_overrides_t`, one `sce_optional_bool_t` for each flag
  (`header_z`), `{codec}_overrides_none()` and `{codec}_encode_source_overriding(src, ctx, w, overrides)`, which
  writes a flag the overrides hold in place of the value's. `{codec}_encode_source(src, ctx, w)` and
  `{codec}_encode` are unchanged and set none. A name of yours that collides with these now collides with the header.
- A chain closed by an entry flag writes that flag itself: set on every entry but the last, clear on the last. The
  flag each entry of your value holds is no longer what the wire carries; a value whose entries said otherwise now
  writes a chain its decode reads back whole.
- A chain closed by an entry flag holds one entry or more: `{codec}_{chain}_list_make` answers
  `SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE` for an empty one, and `{codec}_encode` refuses a value whose `{chain}_len` is
  zero with the same status before the first byte.

## A printed C11 codec reads the flag inputs its value says, and takes the others (ADR 0081 step 4)

Landing: the commit that adds this section; every C11 tree is regenerated after it. The printed set grows by the codecs
that take flag inputs (`codec_zenoh_wireexpr`, `codec_zenoh_decl_kexpr`, `codec_init_cookie_body` among the
resources), each of whose other forms the printer already lowered.

- `{codec}_encode`, `{codec}_encode_to_buf` and `{codec}_encode_source` of a printed codec take only the flag inputs
  the value does not say, after the writer (or `out_len`) and before any overrides; an input the value says (the one
  field gated on it, or a body that says it) is read off the value (docs/adr/0065 §6 R4a). Drop that argument from
  every call; the decode still takes every input. `{codec}_input_<name>(src, ctx)` answers what a source says,
  a `sce_optional_uint8_t` where the value says it in some of its values only.
- A printed encode refuses with `SCE_FORGE_CODEC_PRESENT_IF_MISMATCH`, before the first byte, a value whose field
  disagrees with a gate the encode cannot derive, or whose body or entries say an input otherwise than the value
  hands it.
- A broadcast log over a printed element that says a flag input no longer takes it: `{log}_publish` reads it off the
  element and stores it as the element says it. Where the element says some flags and not others, `{log}_publish`
  takes `const {log}_given_flags_t *given` with the others; where it says all of them, it takes no flags. The read
  result still returns every flag.
- A flag the value says in some of its values only, whose `{codec}_input_<name>` answers a `sce_optional_uint8_t`,
  is given in `{log}_given_flags_t` as well: `{log}_publish` stores what the value says where it says it (`present`)
  and the given bit where it says nothing, and hands the encode no such input. The fix was landed after this section;
  the logs before it did not compile.

## A printed C11 codec derives the tag of the arm its value holds (ADR 0081 step 4)

Landing: the commit that adds this section; every C11 tree is regenerated after it. The printed set grows by the codecs
that hold a variant of arms the printer prints, whatever holds its tag (`codec_variant_dispatch`, `codec_origin_choice`,
`codec_variant_peek_basic`, `codec_source_leaf` among the resources), and by the parents that dispatch on the tag of
a body they embed (`codec_source_parent_tag`).

- The field a variant's tag is read from (`<sce:variant tag="msg_id">`) is no member of a printed codec's struct: the
  encode writes the tag of the arm `body.kind` names, the one the document gives a known arm and `body.default_tag`
  for the catch-all. Delete each assignment to the field and set the arm instead. A tag held in a flag of a carrier
  (`tag="header.mid"`) stays a member of the carrier, and the encode writes the arm's tag over the bits the value
  holds there, as a parent writes the tag of a body's arm into the flag that dispatches it.
- `{codec}_source_t` of a codec with a variant ends with `body`, a function answering `{codec}_body_ref_t`: the arm's
  kind, the catch-all's tag, and the arm's body as `{arm}_source_ref_t` in the union's member of the arm, named as
  the struct's own union names it. A table of a consumer's own presents its arm this way.
- `{codec}_input_<name>` of an input the arms say answers what the arm the source holds says, a
  `sce_optional_uint8_t` where some arm does not read it.

## A printed C11 codec holds the fields one gate decides together as one group (ADR 0081 step 4)

Landing: the commit that adds this section; every C11 tree is regenerated after it. The printed set grows by the
codecs that hold a group a gate of a flag or of a flag input decides (`codec_group_enum`, `codec_init_syn_body`,
`codec_init_syn_envelope` among the resources).

- The fields a group holds (docs/adr/0065 §6 R4: two or more fields one flag decides, or one disjunction of the
  codec's own flags) are no members of a printed codec's struct. The struct holds the group as one member named after
  its gates (`flags_has_session`), of `{codec}_{group}_t`: where the group has several arms, `kind`, one constant of
  `{codec}_{group}_kind_t`, and the arm's members in `arm.<arm>`; where it has one, the members themselves. Where the
  gates allow no arm the member is the optional value of it, `{ present, value }`. Delete each assignment to a field
  the group holds, and set the arm and its members instead; the flags the gates read are derived from the arm.
- `{codec}_source_t` gains a function for each group after the elements, answering the group as the struct holds it.
  A table of a consumer's own presents each group this way.
- `{codec}_input_<name>` of an input a group decides answers whether the arm the source holds sets it.

## A printed C11 codec holds a group's byte strings, bodies and lists in the arm (ADR 0081 step 4)

Landing: the commit that adds this section; every C11 tree is regenerated after it. The printed set grows by the
codecs whose groups hold a byte string, a text, a body or a list, or the length of one on the side where
it is absent (`codec_present_if_length_ref`, `codec_present_if_length_from` among the resources).

- An arm holds a byte string or a text in `sce_static_bytes_<N>_t` (`.data`, `.len`), the buffer a gated one is held
  in, a body as its codec's struct, and a list as `{entry}_list_<N>_t` (`.data`, `.len`). A length or a count the value
  states on the side where its content is absent is a member of that side's arm, and leaves the struct as every other
  member of the group does. Set the member in the arm as the struct holds it.
- A group with such a member is presented by `{codec}_source_t` as `{codec}_{group}_ref_t` (its optional value,
  `{codec}_{group}_ref_optional_t`, where the gates allow no arm): the same `kind` and arms, each member as an
  element of its type is presented, a view made by `{codec}_{member}_bytes_make` or `_text_make`, the pair of a
  body's source, or a list made by `{codec}_{member}_list_make`. A table of a consumer's own presents such a group
  this way, each member viewed where the consumer holds it.
- The decode writes each such member into the arm of the group the gates it read select, and the struct holds it
  nowhere else.

## A printed C11 codec holds a list to the law its entries say their inputs by (ADR 0081 step 4)

Landing: the commit that adds this section; every C11 tree is regenerated after it. The printed set grows by the codecs
that hold a list whose entries say the input it hands them (`codec_repeat_flag_carrier` among the resources), and by
the chains that hand an entry whether the entry before it was of a kind (`codec_chain_handed`).

- `{codec}_{list}_list_t` of such a list holds `start_<input>` after `count`, the value every entry says of an input
  the list hands them all, and `{codec}_{list}_list_make` takes it after the entry's table:
  `make(&list, walk, ctx, entry_table, start)`. The maker refuses a list an entry of which says another value, or,
  for an input a chain hands from the entry before, other than whether the entry before is of the kind the bind
  waits for, with `SCE_FORGE_CODEC_PRESENT_IF_MISMATCH`. A table of a consumer's own makes its list so.
- The struct holds the start beside the list, `{list}_start_<input>`: set it to the value the entries say, also where
  the list is empty. The flag the list's import binds the input to (`head.W`) is derived from it, and the bit the
  struct holds there is written over. A decode sets the start from the frame.

## A server's stores are sealed at rest, and a session store lists a session by its entry (ADR 0109 D8)

Landing: the commits that add this section. No generated tree changes; a consumer that writes a store of its own,
wraps one, or reads the store's file changes that code.

- `SessionStore` gains three methods. `indexed_after(after, limit)` lists the sessions a store holds, a page at a
  time, by their entries in byte order, and has no default: a store of the consumer's own implements it (a store
  that keeps keys as they are answers its keys). `indexed(key)` and `key_of(entry)` have defaults that keep keys as
  they are; a store that wraps another forwards all three, as `Sealed` does. `Due::key` is the entry a store lists
  the session under, and a host that wakes what came due loads it by `store.key_of(&due.key)`, as `Pool::due` and
  `checkpoint::wake_due` now do.
- `PinStore` keeps any bytes: `pinned(name)` answers `Result<Option<Vec<u8>>, Failure>`, `pin(name, &pin)` takes
  `&[u8]` and answers `Vec<u8>`, and a store implements `pins()` (every pin as a `PinRow`) and
  `repin(name, held, pin)` (a replacement made from the bytes it read). A caller that compared the answer with a
  `[u8; 32]` digest compares it with `same_secret(&held, &digest)` unchanged.
- `TokenRow` has a field `sealed: Vec<u8>`, empty in a row its issuer writes (`sealed: Vec::new()`), and
  `TokenStore` gains `reseal(digest, held, sealed)`. `SqliteStore`'s layout is 4, and a file of layout 3 is brought
  to it when opened; a build before this one refuses a file of layout 4.
- To seal a store, open it as `Sealed::new(store, SealingKeys::from_keyring(&keyring, now_ms, &mut random)?)` of
  `sce_rust_crypto::sealed` and hand the sealed store where the store was handed (`docs/SCE_SERVER_DEPLOY.md`
  section 3). An SQL read of a sealed file shows entries in place of keys; `Sealed::digest_of(key)` names the entry of
  a key.

## An https exchange is signed end to end, and a client verifies what its server sent (ADR 0109 D9)

Landing: the commits that add this section. The engine vocabulary `stdlib/engine/error_reason.scxml` gains
`responseUnauthenticated` (84), so every runtime tree generated from it is regenerated (`regen-runtime-rust`,
`-cpp`, `-c`, `-go`, `-kotlin`, `-python`, `-swift`); a consumer regenerates its Mesh peer tables and its C++
routers, which carry the new deploy keys.

- The `ErrorReason` of every engine has a member more, `ResponseUnauthenticated` (`responseUnauthenticated`, a
  communication code). A `match` or `switch` over it that must be exhaustive names it. SCE_MESH.md section 16.7 has a
  row 19 of that reason, which the Rust host core's and the C++ client raise; the C++ `kReasonCodeTable` has 19 rows.
- Rust `LinkEvent` has a variant more, `Unauthenticated(peer, words)`: an answer a link could not verify, which
  `deliver` hands to `Endpoint::peer_unauthenticated` (row 19). A `match` over `LinkEvent` names it; a host that hands
  every event to `deliver` changes nothing.
- The peer table's `PeerLink::HttpsDial` carries `verify: Option<&str>` (a trust set's name) and
  `PeerLink::HttpsAccept` carries `sign: Option<&str>` (a key's id) and `max_skew_ms`; `HttpsAuthenticator` has
  `Key`. A generated table has them; one written by hand adds `verify: None`, `sign: None` and `max_skew_ms: 300_000`.
- `ClientSettings::from_peer(own, peer, credential, trusted)` takes the keys of the trust set the link's `verify`
  names, `None` for a link that names none, and answers `None` when the two disagree. `ClientSettings` has a field
  `verify: Option<Vec<TrustedKey>>`, which `ClientSettings::new` leaves `None`. `Credential` has `Key(RequestSigner)`;
  a `match` over it names it.
- The Rust https server's `ServerSettings` has `signer: Option<ResponseSigner>` and `max_skew`; `Authenticator` has
  `Key(KeyPins)`, and a `match` over it names it. `Listening` has `sign`, the key its bindings name, and
  `Listening::on` refuses an address whose bindings name two. `HttpsServer::serve` reads a request's target in
  `https` under TLS and `http` without it; `serve_connection` and `serve_accepted` read it in `https`.
- The C++ client: `Authenticator` has `Key`; `ClientConfig` has `verify`; `ClientHost` has `crypto` (the host's
  `SCE::StandardHost::CoseCrypto`, `host/CoseCrypto.h`) and a constructor `ClientHost(transport, credentials,
  crypto)` whose last two default to none, so `ClientHost{&transport, &credentials}` reads as before;
  `Credentials` has two virtual members with defaults, `requestKeySeed(peer)` and `trustSet(name)`, which a host
  that signs or verifies overrides. `Client::start` answers false for a binding that names `verify` when the host
  gave no crypto or holds no such trust set. `CoseCrypto` is declared in `host/CoseCrypto.h`, which `host/CoseHost.h`
  includes, so a host that included `CoseHost.h` changes nothing.
- The C++ client's message signatures are `SCE::Mesh::Https::Signatures` (`mesh/transports/HttpsSignature.h`,
  compiled into `sce_mesh_common`): it links no cryptographic library, and a router whose bindings sign or verify is
  handed `SodiumCoseCrypto` (`host/SodiumCoseCrypto.h`, the `sce_host_cose` target on libsodium).

## A server keeps what it sends a durable client until the client acknowledges it, and stops in order (ADR 0109 D10)

Landing: the commits that add this section. No generated tree changes; a consumer regenerates its Rust Mesh peer
tables, which carry the new deploy keys, and changes the code that implements or wraps a session store, matches on
`LinkEvent`, or writes a peer table by hand.

- `SessionStore`'s one write is `write(key, &Write)`, which keeps or removes the session (`Change`), appends to
  outboxes (`Write::outbox`, each an `Append`) and takes the session's notes (`Write::notes_through`) in one
  transaction, and answers `Written` (the version, `0` once removed, and where each append was kept). `put` and
  `delete` are provided methods built on it and are no longer implemented: a store of the consumer's own implements
  `write`, and a store that wraps another forwards `write` where it forwarded `put` and `delete`, telling a removal
  by `Change::Remove`. The outbox calls (`append`, `outbox`, `open_outbox`, `acknowledge`, `expire`, `notes`) answer
  `NoOutbox` by default; a store that serves a durable binding implements them, held to
  `sce_rust_session_store::outbox_conformance`. `SqliteStore`'s layout is 5, and a file of layout 1 to 4 is brought
  to it when opened; a build before this one refuses a file of layout 5.
- Rust `LinkEvent` has a variant more, `Carried(peer, envelopes)`: what a `200` carried under `receipt: durable`,
  which `deliver` hands to `Endpoint::peer_carried`. A `match` over `LinkEvent` names it; a host that hands every
  event to `deliver` changes nothing.
- The peer table's `PeerLink::HttpsDial` carries `receipt: Receipt` and `PeerLink::HttpsAccept` carries `receipt`
  and `retain_ms`. A generated table has them; one written by hand adds `receipt: Receipt::Transport` and
  `retain_ms: 2_592_000_000`. `Machine::router` makes a router checkpoint and send durably to a dialing `https` peer
  under `Receipt::Durable`. `ConfigError` has `BadReceipt`, and `PoolError` has `OutboxExpired`; a `match` over
  either names it.
- A pool whose accepting `https` binding is durable keeps each client's outbox (`Pool::outboxes`): the host gives it
  to the server before the server serves (`HttpsServer::keep_outboxes`), calls `Pool::expire` on its clock loop's
  schedule, and stops with `HttpsServer::stop` and then `Pool::stop` (`docs/SCE_SERVER_DEPLOY.md` section 4.1).
  `HttpsServer::serve` answers an error of kind `Interrupted` once the server was stopped. `ClientSettings` has a
  field `durable: bool`, which `ClientSettings::new` leaves false and `from_peer` reads from the link; a Rust client
  under it acknowledges what `HttpsClient::held` was told.
- deploy.yaml takes `persistence: checkpoint` and a `receipt: { window, retry_ms }` block on a machine, `receipt:` on
  a binding and `retain_ms` on an accepting `https` binding (`docs/SCE_ACCEPTED_SUBSET.md` section 2.8), with four
  new codes: `mesh/deploy-invalid-receipt`, `mesh/deploy-receipt-without-persistence`,
  `mesh/codegen-durable-receipt-unsupported` and `mesh/codegen-persistence-without-saved-state`.

## A host keeps the key-value feature in the store it is built with, durably when that store is (ADR 0109 D13)

Landing: the commits that add this section. No generated tree changes; a consumer that builds a reference host,
reads its store, writes a session store's `Write` by hand, or implements a session store changes that code.

- `sce_rust_session_store::KvStore` is the contract of the key-value feature's store (get, put, put-if, delete,
  next-key, a listing, the first result of each put-if by its `Identity`, and a re-seal), held to
  `sce_rust_session_store::kv_conformance`. `MemoryStore` and `SqliteStore` implement it; `SqliteStore`'s layout is 6,
  and a file of layout 1 to 5 is brought to it when opened; a build before this one refuses a file of layout 6.
  `Sealed<S>` implements it over a store that does, with `Sealed::reseal_values` for a rotation.
- `MemoryStore` and `SqliteStore` now implement two contracts whose methods share names (`get`, `put`, `delete`): a
  call on one of them in a scope that imports both `SessionStore` and `KvStore` names its contract
  (`SessionStore::get(&store, key)`).
- `Write` has a field `sessions: &[&str]`, the session ids a removal ends, whose first results it deletes; the
  constructors `Write::put` and `Write::delete` leave it empty, and a `Write { .. }` written field by field adds
  `sessions: &[]`. A store that wraps another passes it on, as `Sealed` does with each id's entry. The pool names
  the sessions of a finished machine's tree that started a host-run invoke.
- Rust: `ReferenceHost::with_kv_store(clock, transport, store)` builds a host on a store of the embedding's;
  `ReferenceHost::new` builds one on a `MemoryStore`, as before. `ReferenceHost::store_entries` answers a `Result`,
  the store's `Failure` (re-exported as `StoreFailure`) when it cannot list, where it answered the list. The host
  keeps no table of first results of its own: the store keeps them.
- C++: `ReferenceHost(clock, transport, store)` builds a host on a `SCE::StandardHost::KvStore` the embedding gives
  and that outlives it; `ReferenceHost(clock, transport)` builds one on a `MemoryKvStore` of its own, as before.
  `ReferenceHost` is no longer copied. `storeEntries()` answers `std::optional`, nothing when the store cannot list.

## A host keeps a durable audit log, and a schema marks the fields it redacts (ADR 0109 D14)

Landing: the commits that add this section. The standard library gains `stdlib/host/audit_append_request.scxml`
and `audit_append_result.scxml`, and the fixture `static_host_cose.scxml` an append, so the static-datamodel trees
are regenerated; a consumer regenerates a machine only when it appends to the log.

- A new standard operation `sce-host-audit-append` (request `stream`, `entry`, `sensitivity`; result `sequence`),
  served on Rust and C++ and refused on every other lane by `codegen/standard-host-type-not-served`. An `<invoke>`
  of it names its entry's schema with `sce:entry`, and its `entry` is a record of that schema; a field of an event
  schema may carry `sce:sensitivity="secret"` or `"personal"`. A new diagnostic code,
  `validation/audit-entry-schema`; a `match` over `DiagnosticCode` names `ValidationAuditEntrySchema`, and one over
  `ValidationError` names `AuditEntrySchema`.
- `ForgeField` has a field `sensitivity: Option<Sensitivity>`, which a field built field by field gives as `None`;
  `UnsupportedInvokeInfo` has `entry_schema` and `entry_schema_at`, which `..Default::default()` fills.
- `sce_rust_session_store::AuditStore` is the contract of the log, held to `audit_conformance`; `MemoryStore` and
  `SqliteStore` implement it, and `SqliteStore`'s layout is 7: a file of layout 1 to 6 is brought to it when opened,
  and a build before this one refuses a file of layout 7. `Sealed<S>` implements it over a store that does. A
  removal of a session (`Write::sessions`) deletes the identities its appends were kept under too.
- `sce_rust_crypto::audit` holds the chain, the checkpoints, `Writer`, `verify` and `retain`; the key ring has
  `audit_seed` and `audit_pseudonym` (`AUDIT_SIGNING_KEY_ID`, `AUDIT_PSEUDONYM_KEY_ID`).
- Rust `ReferenceHost` has `set_audit_store`, `set_audit_streams`, `audit_store`, `audit_public_key`,
  `audit_verify`, `audit_stop` and `audit_retain`; `TYPES` holds 27 types. C++ has `AuditFeature`
  (host/AuditHost.h), which an embedding adds to its host as it adds the COSE feature.
- The scenario format has a host directive `audit` and a host state `audit` (docs/SCE_HOST_FEATURES.md section 8).

## The bounds of the signing and sealing records are named, and a host is given its build's (ADR 0109 D17)

Landing: the commits that add this section. The records `stdlib/host/cose_*.scxml` name their bounds, and the
fixture `static_host_cose.scxml` names them on its variables, so the static-datamodel trees are regenerated; a
consumer built with no `--limit` keeps every bound at its number and regenerates only to take the new
`source-hash` lines.

- The bounds are `cose_payload` (4096), `cose_signed` (4352), `cose_plaintext` (4352) and `cose_sealed` (4480),
  which `--limit` moves. A machine that imports the records declares each as a constant of its `<Machine>Limits`,
  which a machine that signs or seals gains where it had none. A variable a consumer hands to or takes from one of
  the fields at a moved bound names the bound in its type (`bytes[cose_payload=4096]`), or a build that moves the
  bound refuses the assignment as it refuses any text wider than its variable.
- A new diagnostic code, `codegen/standard-host-bound-relation`: a build whose `cose_signed` is below
  `cose_payload` and 256, or whose `cose_sealed` is below `cose_plaintext` and 128. A `match` over `DiagnosticCode`
  names `CodegenStandardHostBoundRelation`, and one over `GenerateError` names it with its fields. The table of
  relations is `sce_build::forge::standard_host::BOUND_RELATIONS`.
- Rust `sce_rust_host_features`: `RANDOM_BYTES_MAX` and `MAC_MESSAGE_MAX` are gone; `NamedBounds` (with
  `NamedBounds::LIBRARY`) holds the six named bounds of sections 10 to 12 and `ReferenceHost::set_named_bounds`
  gives a host its build's. A host given none judges by the library's numbers, as before.
- C++ `host/CoseHost.h`: `CoseBounds::PAYLOAD`, `SIGN1`, `PLAINTEXT`, `ENCRYPT0`, `RANDOM_DRAW` and `MAC_MESSAGE`
  are gone; `NamedBounds` holds them, and `CoseFeature(crypto, bounds)` takes one, the library's numbers when
  omitted (`CoseFeature(crypto)` keeps its meaning). `namedBounds()` answers what the feature judges by.

## A pool commits its sessions' checkpoints together, and a server tells its host per client (ADR 0109 D15)

Landing: the commits that add this section. No generated tree is committed with a change; a consumer regenerates its
Rust Mesh peer tables, which carry the new deploy key, and changes the code that implements or wraps a session store,
builds `Outboxes` itself, writes a peer table by hand, or implements `ServerHost`.

- `SessionStore` has `write_many(&[Batched]) -> Result<Vec<Decided>, Failure>`: a batch in one transaction, durable as
  a whole on return and decided item by item (`Batched::Write`, `Batched::Acknowledge`; `Committed::Written`,
  `Committed::Acknowledged`). It is provided: a store of the consumer's own keeps working, each item its own
  transaction, and implements it to share one; a store that wraps another forwards it, as `Sealed` does, or the
  wrapper's batches lose the wrapped store's single transaction. It is held to
  `conformance::a_batch_is_decided_item_by_item`, `conformance::a_batch_sees_its_earlier_items_and_is_seen_whole_on_return`
  and `outbox_conformance::a_batch_appends_and_acknowledges_item_by_item`.
- `sce_rust_mesh::commit::Committer` commits a store's writes in groups; the pool builds one over its store
  (`Pool::committer`). `Outboxes::new` and `Outboxes::of_machine` take an `Arc<Committer>` where they took the store;
  `Outboxes::acknowledge` waits for the commit that holds the deletion, so a caller on an asynchronous runtime calls
  it where it may block (`spawn_blocking`).
- The peer table's `Sessions` has `commit_delay_us: u64`; a generated table has it, and one written by hand adds
  `commit_delay_us: 0`. deploy.yaml's `sessions:` takes `commit_delay_us` (at most 100000, refused past it as
  `mesh/deploy-invalid-sessions`).
- `ServerHost::deliver` is called concurrently for different clients, one call at a time for each, each call carrying
  one client's events (a lost client's `LinkEvent::Lost` included, which was told for all absent clients in one
  call). A host whose state is shared by every client takes a lock of its own; a host over a keyed pool needs none.

## A server reports what it does through a metrics port, and says whether it is ready (ADR 0109 D16)

Landing: the commits that add this section. No generated tree changes, and no existing constructor changes: a
consumer that gives no adapter reports nothing and builds as before. A consumer that wants the metrics, or the
health checks, adds the calls below; one that implements or wraps a part named here reads the notes on it.

- A new crate, `sce-rust-metrics`, of no dependency: the `Metrics` trait (`count`, `adjust`, `observe`), the series
  as values of `Counter`, `Gauge` and `Histogram` whose labels are variants of closed enums, the registry
  `FAMILIES` (`REGISTRY` is `sce-metrics-1`), `NoMetrics`, the reference adapter `openmetrics::OpenMetrics`
  (`render()`, `CONTENT_TYPE`) and `recording::Recording` for tests. `Counter`, `Gauge` and `Histogram` are
  `#[non_exhaustive]`: an adapter that matches on them has a `_` arm, and one that renders by `family()` and
  `labels()` needs none.
- Rust: `HttpsServer::observed`, `Pool::observed`, `Committer::observed` and `HttpsClient::start_observed` take an
  `Arc<dyn Metrics>` beside the arguments of `new` and `start`, which keep working; `ReferenceHost::set_metrics`
  gives the reference host one. `HttpsServer::health()` and `Pool::health()` answer
  `sce_rust_mesh::health::Health` (`accepting`, `stopping`, `store_reachable`, `ready()`, `stopped()`, `and`);
  each reads the store, so a program on tokio calls it on the blocking pool. `Committer::store_answers` and
  `Outboxes::store_answers` are the reads they make. `Authenticator::kind` names an authenticator by
  `AuthenticatorKind`.
- C++: `host/Metrics.h` holds `SCE::Metrics::Metrics` (`count`, `observe`), `NoMetrics` and `Recording`, and the
  series the C++ side reports (`Counter::clientExchanges`, `Counter::hostOperationFailures`,
  `Counter::auditAppends`, `Histogram::hostOperationDuration`). `ReferenceHost::setMetrics`,
  `AuditFeature::setMetrics` and the new member `ClientHost::metrics` (null by default) give it; each adapter
  outlives what it is given to. A `ClientHost` built by its constructor, or member by member, keeps working.
- The registry of names, the reasons a server sheds and the readiness and liveness checks are
  `docs/SCE_SERVER_DEPLOY.md` section 10.

## A Rust record or enum unit is a key of a map, and a crate that compiles one names `sce-portable-bytes` (ADR 0108)

Landing: ADR 0108 steps 6 to 7b (`350b7fedda5`, `8f64285f8af`, `430aa484a79`). Every Rust unit generated from an
event schema or an enum document is regenerated.

- A Rust enum unit, and a Rust event-schema unit whose every field is a key type (an integer, `bool`, an enum or a
  bounded text), now implements `::sce_portable_bytes::MapKey` (ADR 0108, D1 and D6 item 4). The impl is in the
  unit because a record that keys two machines' maps can be implemented only once. The impl names the crate by its
  absolute path, so **a crate that includes such a unit as a module must depend on `sce-portable-bytes` directly**.
  A re-export through `sce-rust-runtime` does not satisfy `::sce_portable_bytes`. Without the dependency the build
  fails with `E0433` at each `impl ::sce_portable_bytes::MapKey`. A crate that already depended on it, because a
  unit held a bounded text (`SceString<N>`), needs nothing more.
- A map's record, enum and union entries are held in the type the document's own unit declares (Rust
  `<schema>::<Schema>Payload`, C11 `<Schema>Payload_t`), not in the machine's own record type. A host that reads a
  map through the snapshot gets entries in the types its codecs already use. A statechart's put and read cross one
  entry to and from the machine's record.
- A `--no-std` Rust machine that holds a map, or calls an algorithm that builds a map with no map to derive a seed
  from, takes `map_seed: ::sce_rust_runtime::MapSeed` at construction (ADR 0108, D8). A host without entropy passes
  a fixed seed and accepts the residue the generated header states. A C11 machine takes the seed the same way.
- A new diagnostic code, `algorithm/inout-on-may-fail`: an `inout` map slot on an algorithm that declares
  `may-fail`. A `match` over `DiagnosticCode` names `AlgorithmInoutOnMayFail`.

## A test component's take step is a feature of the Rust runtime, and a statechart pays nothing for it

Landing: the commits that add this section. No generated tree changes. The take step of a test component
(docs/SCE_TEST_PROFILE.md §4.4, P4 step 1), which the shared Rust microstep ran over the selected transitions before
it exited anything, was in every build of `sce-rust-runtime`, so a program of statecharts paid for a step none of its
machines has. It is now the runtime's `test-component` feature.

- A crate that compiles a test component (`sce:kind="test-component"`) names `sce-rust-runtime/test-component` in its
  `Cargo.toml`, for example `features = ["std", "test-component"]`; the feature asks for `std`, which the test
  runtime (`sce_rust_runtime::test`) already needs. Without it the generated policy of the component does not
  compile: it defines `StatePolicy::TAKES_TRANSITIONS` and `StatePolicy::take_transition`, which only the feature
  declares, and rustc reports each as not a member of `StatePolicy`; the generated line of `TAKES_TRANSITIONS` names
  the feature in a comment.
- A crate of statecharts changes nothing. Without the feature `Behaviour::take_transition`,
  `StatePolicy::TAKES_TRANSITIONS`, `StatePolicy::take_transition` and `helpers::microstep::take_transitions` are
  absent, and the microstep is Appendix D's exit, content and entry. Such a program no longer pays, per the
  measurement a bare-metal consumer made on its Cortex-M4 images: one indirect call per microstep, about 152 bytes of
  `.text` and 16 bytes of the static stack bound.
- The feature only adds (docs/adr/0053). A build that unifies it in for a crate holding a test component compiles a
  statechart crate beside it unchanged: a statechart's policy names neither item, answers `TAKES_TRANSITIONS` false,
  and is never asked to take a transition. Such a build carries the step's call once per selected transition.
- C11 and C++ need nothing: C11 writes the step into a test component's machine only, and the C++ engine dispatches
  it at compile time to a policy that declares `takeTransition`. The Go, Kotlin, Python and Swift runtimes keep the
  step in every build (docs/SCE_TEST_PROFILE.md §4.4 says why).

## A `<log>` writes a marked value as its marker, and only a `sce-static` statechart imports a marked schema (ADR 0109 Open question 9)

Landing: the commits that add this section. No committed generated tree changes: no fixture logs a marked field.

- A `sce-static` machine's `<log expr>` that reads a field its schema marks with `sce:sensitivity`, at any depth, or a
  value computed from one, now writes `sce-secret` (a `secret` field) or `sce-personal` (a `personal` one) where it
  wrote the value, on every lane and in the Interpreter's lowering, the label unchanged. A reader of the log line
  that parsed the value finds the marker; a `<log>` of an unmarked field writes what it wrote before. A consumer
  regenerates a machine whose `<log>` reads a marked field.
- A statechart under `datamodel="ecmascript"` or `"null"` that imports an event schema or a union marking a field, at
  any depth, is refused at the `<sce:import>` as `validation/attribute-rule-violated` on its `src`. Declare
  `datamodel="sce-static"`, or import a schema that marks nothing. No diagnostic code is added.
- `SCXMLModel` has a field `imported_marks`, which `..Default::default()` fills;
  `crate::forge::import_source::type_scope_and_marks` reads it with the type scope, and `type_scope` answers as
  before. `Sensitivity` has `stronger` and `log_marker`.

## A rotation re-seals the outboxes and the audit log as it re-seals every other row (ADR 0109 D8)

Landing: the commits that add this section. No generated tree changes, and no layout changes; a consumer that
implements or wraps an audit store, or wraps a session store that keeps outboxes, changes that code.

- `AuditStore` has three required methods: `audit_streams_after(after, limit)`, the streams a page at a time by the
  names the store keeps them under; `audit_reseal_row(stream, sequence, held, entry)` and
  `audit_reseal_checkpoint(stream, sequence, held, signature)`, a replacement of an entry's or a signature's bytes
  from the bytes held, every other column kept. A store of the consumer's own implements them, held to
  `audit_conformance::an_entry_and_a_signature_are_replaced_only_from_what_they_hold`; a store that wraps another
  forwards them. `audit_indexed(stream)` is provided: a store that keeps names as they are leaves it.
- `SessionStore` has `outbox_clients_after`, `reseal_entry` and `reseal_note`, provided as the other outbox calls
  are (they answer `NoOutbox`): a store that keeps outboxes implements them, held to
  `outbox_conformance::an_entry_and_a_note_are_replaced_only_from_what_they_hold`, and one that wraps such a store
  forwards them.
- `Sealed::reseal_outboxes()` and `Sealed::reseal_audit()` join the other passes of a rotation
  (`docs/SCE_SERVER_DEPLOY.md` section 3, "Rotation"); a retired sealing key may be destroyed once every pass
  answers no row left and none refused.

## A CBOR decode reads a record of an earlier revision of its schema (ADR 0101 §3.6, ADR 0044)

Landing: the branch `cbor-decode-revisions`. Every generated CBOR codec that reaches a record whose event schema
declares a field with `sce:since` is regenerated; a codec whose records all have one revision generates the bytes it
generated before.

- What a decode accepts widens. A record's map that lacks the key of a field a later revision added used to be
  refused as `CborRequiredKeyMissing`; it now reads that field's `sce:default`, or the empty list for a list.
  A consumer that relied on the refusal to detect a peer built at an older revision of the schema no longer gets
  one: the decoded value holds the default, as the JSON lift's does. A map that lacks a field of the first
  revision is still refused.
- An optional field whose key is missing reads absent, as it did, even where it declares `sce:default`: a
  codec spells absence by leaving the key out, so it cannot tell an older writer from one whose field is absent.
  A consumer that wants the default for such a field reads it from the schema; the JSON lift, whose wire spells
  absence `null`, reads the default there.
- The encode is unchanged: it writes every field of the value, a defaulted one under its key, so a map read from
  an earlier revision is written again in the later revision's form.
- Rust, `sce_build::forge::value_type::ScopedRecord` has a new public member, `added` (the fields a later
  revision added, by id, each an `AddedField { since, default }`); a literal that builds one names it, as
  `added: Default::default()` where the record has one revision. `TypeEnv` has a provided method,
  `record_added`, which an implementation that reads records with revisions answers. `encode_plan::CborField`
  has a new public member, `default`, the deterministic CBOR of what a missing key reads.

## A C11 machine's core and the runtime headers include no hosted header (ADR 0110)

Landing: the commits that add this section (ADR 0110 steps 1 to 5). The C11 trees are build outputs (ADR 0097): a
consumer regenerates its C11 machines and codecs at the new pin.

- The C11 runtime headers a machine or a codec includes no longer include `<stdio.h>`, `<stdlib.h>`, `<string.h>`,
  `<errno.h>` or `<math.h>` (among them `sce/forge/codec.h`, `cbor.h`, `wire.h`, `optional.h`, `map.h`,
  `text_template.h`, `algorithm.h`, the `queue*.h` headers, and `sce/types.h`, `event_payload.h`, `invoke.h`,
  `host_processor.h`, `send_target.h`, `session_id.h`). A consumer source file that called `printf`, `strlen`,
  `memcpy` or `strtod` with only an SCE header included stops compiling, with an implicit declaration of that
  function; it includes the C header it uses itself. Text routines the runtime needs are its own, in `sce/text.h`
  (`sce_text_length`, `sce_text_compare`, `sce_text_of_u64`, ...), which a consumer may call too.
- A generated machine's `<log>` and the runtime's diagnostics write through two seams the deployment defines,
  declared in `sce/log.h`: `_sce_log_write(level, label, label_len, text, text_len)` and
  `_sce_log_real(level, label, label_len, value)`. A hosted build links `sce_c_runtime_posix` (its `posix/log.c`
  writes each line to `stderr` as before); `sce_c_link_runtime` and `sce_c_runtime_libraries` already name it for a
  machine that logs. A deployment that builds without `SCE_C_RUNTIME_POSIX` defines both, or the link names them as
  undefined.
- `sce/sample.h` (the ownership contract a buffer pool's header and a machine that takes a sample include) no
  longer includes `<assert.h>`, `<stdlib.h>` or `<string.h>`, and its trap is a seam the deployment defines,
  `_sce_ownership_trap(const char *what)` (amended 2026-11-27). The macro `SCE_OWNERSHIP_TRAP` is gone: a build
  that defined it defines the seam instead, and nothing is chosen by `NDEBUG`. A hosted build links
  `sce_c_runtime_posix` (its `posix/ownership.c` writes the violation to `stderr` and aborts), which
  `sce_c_runtime_libraries` names for a machine that states `ownership`; a bare-metal deployment defines it, or
  the link names it as undefined. The seam may return, and the boundary then goes on as a release build does.
- A machine or a codec that carries a real number in an event's data reads and writes it through
  `_sce_real_text` and `_sce_real_read` (`sce/real_text.h`). A hosted build links `sce_c_text`, which
  `sce_c_runtime_libraries` names for a machine that states `real`; a bare-metal deployment defines the two itself.
- A machine's saved state is a unit of its own: the generator writes `<machine>_saved.c` and `<machine>_saved.h`
  beside `<machine>_sm.c`, and `<machine>_save` and the restore are defined there. A host that saves compiles the
  saved unit with the machine and includes `<machine>_saved.h` where it calls them; a build that compiles only
  `<machine>_sm.c` finds them undefined. A deployment that does not persist leaves the unit out.
- `round(x)` and `floor(x)` in a C11 forge kind or a `sce-static` statechart lower to the runtime's
  `sce_forge_real_round` and `sce_forge_real_floor` (`sce/forge/algorithm.h`), not to `llround` and `floor`.
  The answers are the same for every value an `int64_t` holds; past it, and for NaN, they saturate instead of being
  unspecified. A build that linked `-lm` only for a generated transform no longer needs it.
- What a machine costs on a Cortex-M4 with no C library is measured by the gate `c11-mcu`
  (`scripts/gates/c11-mcu.sh`) against `backends/c/mcu/footprint.budget`, and reported in
  `target/c11-mcu/report.md`; `docs/SCE_ACCEPTED_SUBSET.md` §2.15, "What a C11 machine's core links", lists what
  a core may include and what each hosted unit is.

## A Rust map keeps its entries in the storage its type names, not one a feature chose (ADR 0108 D4)

Landing: the commits that add this section. No committed generated tree changes. A generated Rust algorithm that is
lent a map, returns one into its caller's destination or builds one for itself is generic over the storage of those
maps when it is generated again.

- `BoundedMap<K, V, N>` and `BoundedSet<K, N>` take one more parameter, the storage `S: MapStorage`: `Inline`, the
  bound reserved in the value, which never allocates in any build, or `Heap`, grown as the map fills, which exists
  under `sce-portable-bytes/alloc`. A type that names none takes `DefaultMapStorage`, which is what the type was
  before in every build (`Heap` with `alloc`, `Inline` without), so `BoundedMap<K, V, N>` written as a type,
  `BoundedMap::<K, V, N>::with_seed(..)` and a generated machine's map variable mean what they meant. Before, the
  storage followed the crate's `alloc` feature, which Cargo turns on for every crate of a build once one asks for
  it, so a fixed-memory node could not keep its map inline beside a heap node in the same build. `sce_rust_runtime`
  re-exports `Inline`, `MapStorage` and `DefaultMapStorage`; `Heap` is `sce_portable_bytes::Heap`.
- What stops compiling: a call of `saved_state::map_from_saved` or `set_from_saved` that names its generic arguments,
  `set_from_saved::<K, 2>(..)`, names the storage as well, `set_from_saved::<K, 2, DefaultMapStorage>(..)`; one
  whose answer goes into a place of a written type infers it, as a generated machine's does. `PartialEq` now
  compares two maps, or two sets, of different storages, so `a == b` where nothing else says `b`'s storage needs its
  type written. A function of the consumer's own that takes `&BoundedMap<K, V, N>` keeps compiling and takes the
  default storage only.
- How to write it now: a function that should take a map of any storage adds `S: MapStorage` beside its bound and
  takes `&BoundedMap<K, V, N, S>`, as a generated algorithm now does (`S0: MapStorage` beside `const N0: usize`, and
  `SR` for the destination of a map it returns). A call site infers `S` from the map it lends, so a host calls a
  generated algorithm as before. A fixed-memory node that must never allocate names the storage where it declares
  its map, `BoundedMap<K, V, N, Inline>`, and lends it to the same algorithm, whose own maps then follow it inline;
  a `static` of it built with `BoundedMap::with_seed(MapSeed::from_halves(0, 0))` is all zero bytes and placed in
  `.bss`. A heap node in the same build keeps `BoundedMap<K, V, N>` or names `Heap`.

## A record is signed, verified, sealed and opened by name, and crosses as its deterministic CBOR (ADR 0109 D9)

Landing: the commits that add this section. The fixture `static_host_cose.scxml` signs, verifies, seals and opens
a note by name, beside three new event schemas of the fixture directory, so the static-datamodel trees are
regenerated; a consumer regenerates a machine only when one of its invokes names `sce:payload`. A machine that
names none generates the bytes it generated before.

- `<invoke sce:payload="R">` on `sce-host-cose-sign1`, `-verify1`, `-encrypt0` and `-decrypt0` (Rust and C++ only):
  the signing's `payload` and the seal's `plaintext` `<param>` is a record of `R`, written as its deterministic
  CBOR where the invocation starts; the completion of a verification and an opening is bound to a record the build
  derives (`<result alias>Of<invoke>`), whose `payload` (`plaintext`) is an `optional<record:R>`. A machine that
  assigned that field to a byte string assigns it to an `optional<record:R>` instead. Bytes that are no value of
  `R` are the operation's failure `not_a_record`, which a machine that matches `error` reads as any failure code.
- **A Rust crate that compiles such a machine asks for `sce-rust-runtime`'s feature `record-cbor`**, which adds
  the module `record_cbor` and the dependency `sce-forge-runtime` (with `alloc`), the crate whose CBOR items it
  writes and reads. The feature is not a default, since `sce-forge-runtime` declares a newer Rust than the
  runtime's floor; without it the build fails with `E0433` at `::sce_rust_runtime::record_cbor`.
- A C++ machine that names `sce:payload` includes `common/RecordCbor.h`, header-only, which reads JSON with
  `saved/SavedJson.h` and CBOR with `sce/forge/cbor.h`; no library is linked for it.
- A record named by `sce:payload` holds no float and no open enum, at any depth: the codec a peer prints from
  the schema writes values of them (a NaN, a number no variant names) that no payload spells, so the record's two
  writers could not agree, and the build refuses it (`validation/payload-record-schema`). A schema that needs one
  carries the value as an integer of a stated scale, or a closed enum.
- C++ `CoseFeature` has `setTrustedKeys`, public keys by id that a trust set may name with no seed held: a client
  that verifies its server's objects is given the server's public key and nothing else. A trust set's id that names
  a signing key of the host is read as before.
- A new diagnostic code, `validation/payload-record-schema`; a `match` over `DiagnosticCode` names
  `ValidationPayloadRecordSchema`, and one over `ValidationError` names `PayloadRecordSchema`.
  `UnsupportedInvokeInfo` has `payload_schema`, `payload_schema_at`, `payload_result`, `payload_param` and
  `payload_cbor`, which `..Default::default()` fills.
- A record signed by name reads an earlier revision of its schema as a CBOR decode does (ADR 0101 §3.6, ADR
  0044): where the map lacks the key of a field a later revision added, the field reads its `sce:default`, or the
  empty list for a list; an optional field reads absent; a map that lacks a field of the first revision is
  `not_a_record`. A machine built at a later revision verifies or opens what an earlier one signed or sealed and
  receives the record with those values, where a refusal would have stood had the codec read no revisions.
- The description the build writes of a record (`payload_record::describe`, the `payload_cbor` a generated
  machine hands the record codec) gives each field four members, `[id, optional, type, default]`: `default` is the
  lowercase hexadecimal text of the deterministic CBOR a map that lacks the key reads, the bytes the printed
  codec's plan holds (`CborField::default`), or `null`. The record codec reads that one form and refuses a field
  of three members, a default that is no value of its field or is followed by a byte, and a default on an optional
  field, as a description it cannot read. A machine generated before this form is regenerated with the runtime
  that reads it; a host that writes a description by hand writes the fourth member.

## A codec member name the generated code already holds is refused where it holds it

Landing: the commit that adds this section.

- The build now refuses, with `validation/reserved-code-identifier` and a reason naming the member, a name that
  shadowed a member of the generated code. Each was accepted before and produced code that did not compile or ran the
  wrong method:
  - Python: a CBOR or content-line entry, or a positional codec's `<data sce:byte>` field, named `decode`, `encode`,
    `encode_to_bytes`, `_decode_at`, `classmethod`, `field`, `property` or a `__x__` name. Before, only a
    positional `<sce:field>` was checked, and it was not checked against `property` or `_decode_at`.
  - Go: a codec field, flag, repeat, chain or embed whose unexported field spelling (the Pascal name with its first
    letter lowered) is a Go keyword: `chan`, `go`, `map`, `range`, `select`, as written or capitalized (`Map`).
  - Every backend: a field, flag, repeat, chain or embed named `body` beside a `<sce:variant>` (the member that holds
    the arm), and one named `tag` beside a variant whose tag the caller gives (the member that answers it on C++,
    Kotlin, Go, Python and Swift).
  - Every backend: a content-line parameter of a repeated property named `value`, or `values` where the property has
    a separator: the line record's own member.
- A Python positional field named `list` is accepted now; nothing in a positional class body reads `list` any more.
- The generated Python makes a default that names another module's class or enum at call time
  (`field(default_factory=lambda: X())`, `lambda: sce_m.Enum.V`), and a content-line list default is
  `lambda: []`. A CBOR record reader is a module function `_decode_record_<x>` beside `_encode_record_<x>`, no
  longer a static method of the codec class. The values a constructor gives are the same; only private names moved.
- How to write it now: run `sce-codegen --error-format=json check <document> -l <language>` over each document, and
  rename each field the refusal names in the document. The other backends' code for the renamed field changes with it.

## A Rust event-schema unit holds a bounded byte string in `SceBytes<N>` (ADR 0086 §7.4, ADR 0108 D6 item 4)

Landing: the commits that add this section. Every Rust unit generated from an event schema with a `bytes[N]` field
is regenerated; no committed generated tree holds one.

- What changed: a `bytes[N]` field of an event schema's Rust unit (`<schema>::<Schema>Payload`) is
  `::sce_portable_bytes::SceBytes<N>`, the one byte-string type of its bound, which a machine's record, a composed
  value and a statechart's typed payload already hold it in. It was `Vec<u8>`; a bounded text was already
  `SceString<N>`. A record therefore crosses between a machine and its unit as it is, a map holds a record with a
  byte string in its unit's type and is keyed by one (a unit whose every field is a key, a byte string among them,
  implements `MapKey`), a CBOR codec that holds such a record reads the field into the type of its bound, and a test
  template builds it as `sce_bytes!`. A unit with a byte string now compiles on the profile without `alloc`.
- What stops compiling: a consumer's code that builds the unit's struct with a `Vec<u8>` (`body: bytes.to_vec()`,
  `body: vec![..]`), that moves the field into a `Vec<u8>` (`let held: Vec<u8> = payload.body;`), or that grows it
  through a `Vec` method (`push` and `extend_from_slice` answer a `Result` now, refusing past `N`), or that compares
  it with a `Vec<u8>` (`payload.body == expected` where `expected` is one: write `expected.as_slice()`). A read of the
  field as a slice keeps compiling: `SceBytes<N>` derefs to `[u8]`, so `&payload.body`, `payload.body.len()`,
  `payload.body[..]` and `payload.body == b"ab"` mean what they meant. A crate that includes a unit holding a byte
  string and no bounded text named no `sce-portable-bytes` before and must now depend on it directly, as "A Rust
  record or enum unit is a key of a map" says of a unit that names the crate.
- How to write it now: build the field from a slice that fits, `SceBytes::<N>::from_slice(&bytes)?`, which refuses
  one past `N` with `CapacityExceeded`, or from a literal judged where it is written,
  `sce_portable_bytes::sce_bytes!(N, b"ab")`, which does not compile when it does not fit. Take the bytes out as
  `payload.body.as_slice().to_vec()`, or `payload.body.into_vec()` where `sce-portable-bytes/alloc` is on.
- A byte string past `N` is no value of the unit any more, so a CBOR codec that holds the record no longer meets one:
  a test that built such a record and expected its encode to refuse it with `CborOutOfRange` builds the field
  instead and expects `CapacityExceeded` there.

## A server serves a generated machine through `sce_rust_mesh::served`, and a record is named by its schema at every depth (ADR 0112)

Landing: the commits that add this section. Every machine that holds a record whose first revision holds a list or
a record, or a union, has a new shape, so the static-datamodel trees are regenerated; a consumer regenerates a
machine that holds one.

- **A Rust server that serves a generated machine from a keyed pool takes `sce_rust_mesh::served::Served<P, H>`**
  as its `SessionFactory` and writes a `SessionHost<P>` (the policy of each session, the host operations it
  registers) in place of a factory and a machine of its own. The adapter owns the engine's clock
  (`SceClock::Manual`, moved to the pool's wall clock at every run), registers the endpoint and then the host's
  operations before the first macrostep, restores through the declared migration, and saves at the engine's own
  instant, so a pending delayed send is saved as the moment it comes due. A factory written by hand that saved at
  the wall clock it was handed moved every pending send later at each stop by the time since the session last ran.
- **Every generated Rust policy whose machine can be saved implements `sce_rust_runtime::saved_state::PersistentPolicy`**
  (`SHAPE`, `save_at`, `judge`, `restore_with`), the functions of its `<Machine>Persist`. Code that names
  `<Machine>Persist` is unchanged; code generic over the document names `PersistentPolicy`.
- **`sce_rust_mesh::session_conformance`** (feature `conformance`) is the kit a session machine is held to: a
  factory of the host's own runs its five functions over a `Subject`.
- **A shape names a record by its schema, never by its file, and by its first revision at every depth.** The
  `record` and `case` lines of a shape file name the event a record's schema declares and its first revision's
  fields; a `union` line names the variable and its tag. A record whose first revision holds one entry per field
  is named field by field wherever a variable or its elements hold it, as one of a schema of entries alone always
  was. A shape file a build before this landing wrote (`sce-codegen shape`) that holds a `record`, `case` or
  `union` line spells the shape the earlier build named its states by, and a step whose `from` file holds that
  spelling is refused as a change of type. A release built before this landing is therefore upgraded in two
  moves: its own document built with this landing first, which restores every state the release saved (below)
  and saves each under this build's shape at its next checkpoint; then the next version, whose step starts from
  the shape file `sce-codegen shape` writes for the first.
- **A state saved before this landing restores.** The shape of a machine that holds such a record or a union moved,
  and a generated Rust or C++ machine knows the shape the earlier build named it by (`SavedShape::legacy`): a state
  of that shape restores as one of this build, each record the earlier build did not name in `revisions` read at
  this build's revision, which is the revision that build saved it at. A Kotlin, Go, Python or Swift machine holds
  no such list and refuses such a state by its shape, as it refuses any state of another shape.
- **A record grows at every depth on Rust and C++.** A record held below a variable's value (a field of a record, a
  list a record holds, the case of a union) is read at the defaults of the fields its schema's later revisions
  added, as a record variable always was. The lineage of each record carries the steps to it
  (`RecordHolder::path`, `HeldStep` in Rust and C++). Kotlin, Go, Python and Swift refuse a machine that holds
  one by name (`generate/unsupported-feature`, docs/adr/0109 D0), and keep serving every record a variable or its
  elements hold.
- Rust code that writes a `SavedShape`, a `RecordLineage` or a `RecordHolder` by hand gives `legacy: &[]`,
  `tracked_before` (true for a record of entries a variable or its elements hold) and `path: &[]`; C++ code that
  builds a `RecordHolder` gives its `part` and `path`, or leaves them empty.

## An algorithm's `<sce:else>` holds its branch, and a comparison under a comparison keeps its parentheses

Landing: the commits that add this section. Two defects found by a consumer, both of which passed `check`.

- A statement written after the `<sce:else>` of an algorithm's `<sce:if>` is refused with the new code
  `algorithm/statement-after-else` (SCE_FORGE.md §4.12), placed on the statement, with the `<sce:else>` as a
  `must-follow` site. Until now such a statement was read into the then branch, so SCXML's separator form,
  `<sce:else/>` with the else branch after it, generated the else branch's statements under the condition and an
  empty else. A document that wrote that form now gets the refusal: move the else branch inside
  `<sce:else>…</sce:else>`. A `match` over `DiagnosticCode` names `AlgorithmStatementAfterElse`.
- A comparison that is an operand of a comparison, such as `(a === b) === c`, keeps its parentheses on every backend.
  Rust generated `a == b == c`, which rustc refuses. Python generated the same text, which Python runs as
  `a == b and b == c`, so it compiled and gave a different answer. C and C++ generated it with a `-Wparentheses`
  warning. A tree generated from such an expression changes only by the added parentheses. In Python the meaning
  also changes, to the one the document states.

## A statechart hands an algorithm a text parameter, alone or beside a record or a list

Landing: the commits that add this section. A `sce-static` statechart's machine that calls an algorithm with a
text parameter changes where it is generated again; nothing else does.

- A call of an algorithm that takes a text beside a record, a list or a value of an enum is generated on every
  backend. Until now every backend refused it, with "an imported algorithm that takes or returns a record or a list
  has no <language> lowering yet", which named the list. The statechart's adapter takes the text as the view the
  algorithm's own parameter declares (`&str` in Rust, `const std::string&` in C++, `const char *` in C11) and hands
  it on.
- A Rust machine lends the text it holds to such a call, and to a call of an algorithm whose only slots are
  scalars: `f(&(self.s))`. It handed its `SceString` where the algorithm takes `&str`, so a Rust machine that called
  an algorithm with a text parameter did not compile, although `check` passed it.
- What a call still cannot hand over is refused by the slot it is: a byte string parameter, a list of texts or byte
  strings, or a text or a byte string the algorithm returns ("`F(…)`: the text it returns crosses no Rust adapter
  yet").

## A small Rust map keeps no hash index in `Linear` storage (ADR 0108 D4)

Landing: the commits that add this section. Additive: nothing a consumer wrote stops compiling or answers otherwise,
and no committed generated tree changes.

- `sce_portable_bytes` and `sce_rust_runtime` export a third map storage, `Linear`, beside `Inline` and `Heap`. A map
  of a small bound on a target that counts its code names it where it declares the map, `BoundedMap<K, V, N, Linear>`
  or `BoundedSet<K, N, Linear>`: its slots are reserved in the value as `Inline`'s are, and it keeps no hash index,
  each lookup comparing the key with the keys the map holds, at most `N` of them. It hashes no key and no lookup of it
  reads its seed, so an image whose maps are all `Linear` links no key hash and no probe of an index. A map of a
  large bound keeps `Inline` or `Heap`, whose lookup does not grow with `N`.
- `BoundedMap::<K, V, N, Linear>::new()` and `BoundedSet::<K, N, Linear>::new()` are `const fn`s that build the map
  empty with no seed, all zero bytes, so a `static` of it is placed in `.bss`; `Default` builds the same.
  `with_seed` builds it as for any storage, the seed kept only to hand on (`derived_seed`, a copy into another
  storage).
- What the map answers, its order, its saved form, `==` with a map of another storage, `get_mut` and
  `portable::map::value_mut` are as for `Inline`. A generated algorithm takes a `Linear` map where it took any
  storage, with no change to the call, and a map it builds for itself from a `Linear` map is `Linear` too. It draws
  that map's seed by `derived_seed`, which is SipHash-1-3 of the seed, so an image whose algorithms build maps of
  their own still links SipHash for the derivation, though every map in it is `Linear`; a generated machine draws the
  seeds of its own maps, which keep `DefaultMapStorage`, the same way.

## A session store keeps an event journal beside its sessions (ADR 0114 D1 to D3, D5, D6, D8)

Landing: the commits that add this section. No generated tree changes; a consumer that writes a session store's
`Write` field by field, implements or wraps a session store, or opens a store's file by an earlier build changes
that. The document surface, the pool's use and the follower are later steps of ADR 0114: nothing of SCE appends to a
journal yet.

- `Write` has a field `journal: Option<Journal>`, the machine and the facts a write appends to its session's stream;
  the constructors `Write::put` and `Write::delete` leave it `None`, and a `Write { .. }` written field by field adds
  `journal: None`. A store of the consumer's own that keeps no journal fails a write that gives facts with
  `NoJournal`; one that wraps another passes the field on.
- `sce_rust_session_store::JournalStore` is the contract of the journal (`after`, `stream`, `position_at`, `as_of`,
  `observe`, `reseal_journaled`), held to `journal_conformance`. A store over transactions that commit out of the
  order of their numbers answers the kit's hook `JournalHarness::begin` and reports a horizon below what is open.
- `MemoryStore` and `SqliteStore` implement it; `SqliteStore`'s layout is 8, and a file of layout 1 to 7 is brought
  to it when opened; a build before this one refuses a file of layout 8. `Sealed<S>` implements it over a store that
  does, with `Sealed::reseal_journal` for a rotation.
- `Committer` carries a write's facts; one whose bytes are made at its position (`FactData::AtPosition`, which a
  sealing store gives the store it wraps) is refused there.

## The Mesh envelope names the instance of an open machine, and a Rust peer table says whose reply answers (ADR 0113)

Landing: the commits that add this section (ADR 0113 step 3). Every committed tree that holds the generated envelope
is regenerated; a consumer regenerates its Rust peer tables.

- `sce:std/mesh/envelope` has one optional entry more, key 21, `instance`: which instance of a machine that runs as
  an open set of them sends, a text of at most 64 bytes. An envelope without one is written as it was, byte for byte,
  and a decoder built before the key skips it. A C++ caller that builds the generated `Envelope` by its constructor
  passes one argument more, `std::nullopt` for a machine that is not open; a Swift caller of the memberwise `init`
  does the same; a Rust literal that names every field adds `instance: None`, and one that ends in
  `..Envelope::new()` changes nothing. The C++ runtime's `MeshEnvelope` does not hold it.
- deploy.yaml takes `instances: open` on a machine (`docs/SCE_ACCEPTED_SUBSET.md` section 2.8), with three new codes:
  `mesh/deploy-invalid-instances`, `mesh/topology-open-machine-named-literally` and
  `mesh/codegen-open-instances-unsupported`. A `match` over `DiagnosticCode` names them, one over `DeployError`,
  `TopologyError` or `CodegenError` names the variant each has gained, and a `TransportDescriptor` literal gives
  `serves_open_instances`.
- Rust `PeerConfig::responders` is a `Responders`, where it was a list of names: `responders: &["cloud"]` is now
  `responders: Responders::Named(&["cloud"])`, and `Responders::Instance` is the responder of an open machine's
  instance. `Machine` has `open_peers`, the open machines it is bound to, and `instances`, whether it is one itself: a
  generated table has them, and one written by hand adds `open_peers: &[]` and `instances: Instances::One`. The
  generated table of a closed deployment binds the peers it bound.
- `ResolvedTarget::responders` of `sce_build::mesh::topology` is a `Responders` too: `Machines`, the names it held, or
  `Instance`; `machines()` lends the names.
- A binding reached only by a `targetexpr`, an `srcexpr` or a subscription is held to its transport's fields, as one a
  written target reaches always was: a deployment that left out such a binding's `key`, `connect`, `topic` or
  `authenticator` is refused by name where it generated an empty address or stopped the generator.

## An instance of an open machine joins, is fenced and is told an unknown outcome (ADR 0113 step 5)

Landing: the commits that add this section (ADR 0113 step 5). The engine vocabulary
`stdlib/engine/error_reason.scxml` gains `outcomeUnknown` (85), so every runtime tree generated from it is
regenerated (`regen-runtime-rust`, `-cpp`, `-c`, `-go`, `-kotlin`, `-python`, `-swift`), and so is every committed
tree whose source hash covers the standard library.

- The `ErrorReason` of every engine has a member more, `OutcomeUnknown` (`outcomeUnknown`, a communication code). A
  `match` or `switch` over it that must be exhaustive names it. SCE_MESH.md section 16.7 has a row 20 of that
  reason, which the Rust host core's client raises; the C++ `kReasonCodeTable` has 20 rows. Rust `Signal` has a
  variant more, `OutcomeUnknown { invoke_id, envelope_id }`.
- Rust `LinkEvent` has a variant more, `Fenced(peer, envelopes)`, which `deliver` hands to `Endpoint::peer_fenced`.
  A `match` over `LinkEvent` names it; the browser shell tells it as `{"tell": "fenced", "peer", "envelopes"}`.
- Rust `ClientSettings` has a field more, `instance: Option<String>`, `None` from `ClientSettings::new`: a literal
  that ends in `..ClientSettings::new(..)` changes nothing. `ClientError` and `RouterError` each have
  `NotAnInstanceId`. A host whose machine is an instance builds its router with `Router::speak_as_instance`.
- `Judgement` of `sce_rust_mesh::https::server` has a field more, `acting: Option<Principal>`, and is `Clone` and no
  longer `Copy`: a host that copied one clones it. A host of an open machine hands it on with
  `Pool::receive_member_for`; `Pool::receive_member` hands on nobody.
- `Endpoint::receive_within_bound(peer, acting, bytes)` is `Endpoint::receive` for a host that answers its sender by
  what became of the envelope: an instance past `max_instances` is returned to it, to shed.
- `Outboxes::of_machine` keeps an outbox per instance of a durable open binding, so `Pool::outboxes` of a pool bound
  to one is `Some`, and its server is given them (`HttpsServer::keep_outboxes`) as a durable client's are;
  `Outboxes::clients` lists the clients whose outboxes the process holds, and `Router::open_windows` gives a router's
  instances their windows.

## A Rust algorithm and buffer pool hold no operator and no index of their own, and a bounded value can be made with no check

Landing: the commits that add this section. No committed generated tree changes; the Rust codec goldens, five Rust
algorithm goldens and the Rust buffer pool's output do. A consumer regenerates its Rust codecs, algorithms and pools.

- **A crate that compiles a generated Rust algorithm that declares no `may-fail` depends on `sce-forge-runtime`**
  when the body computes an integer `+ - * / %`, a unary `-` or an index read: each such operation, which the
  interval analysis proved (SCE_FORGE.md §3.4.1), is `sce_forge_runtime::algorithm::proven::{add, sub, mul, div, rem,
  neg}::<width>(…)` or `proven::{at, at_ref}(&list, index)`, where it was the operator or `list[(index) as usize]`. Its
  header says `// Runtime: sce_forge_runtime` where it said `none`, and without the dependency the build fails with
  `E0433` at each call. What each computes is unchanged. The crate may deny the lints of
  `sce_build::rust_lint_policy::PANIC_FREE_LINTS` with no `allow` for the file.
- A generated Rust codec reads a fixed count of bytes with `SceCursor::peek_array::<N>()` and the byte a variant
  dispatches on with `SceCursor::peek_u8()`, both new in the runtime, where it indexed a slice it peeked. A short
  input is refused with `NeedMoreBytes` as before, and nothing a consumer calls changed.
- A generated Rust buffer pool reaches its slot tables through a private `SlotIndex`, a type with one value per slot;
  `slot_index_of_ptr` uses checked arithmetic and `FRAGMENT_BITMAP_WORDS` is `usize::div_ceil(n, 32)`. Every public
  signature is unchanged, and an index out of range is answered `None` or `false` as before.
- `Bounded` gains constructors with no `Option`, whose bounds the build checks: `Bounded::proven(array)` (an owned
  list of the array's entries, `MIN <= N <= MAX` and the list able to hold `N`), `Bounded::one(entry)` (bounds that
  hold one entry), `Bounded::widened(bounded)` (a list within bounds as narrow or narrower) and, for a constant,
  `Bounded::<ArrayBytes<CAP>, MAX, MIN>::proven_const(array)`. `ArrayBytes<CAP>` is new: bytes of at most `CAP`
  (at most 255) held by value, `Copy`, made by the `const fn from_array` or the checked `from_slice`. A list type
  that `proven` builds implements the new `FromEntries` (`heapless::Vec`, `ArrayBytes`, and `Vec` with `alloc`).
  Nothing existing changed; a call outside its bounds does not build (`E0080`).

## A Rust policy's behaviour hooks take the numbers its tables are indexed by (ADR 0123)

Landing: the commits that add this section. The committed Rust machines under `sce-specs` change; a consumer
regenerates every Rust machine it generates.

- **A generated machine** is regenerated, and nothing a host calls changes. Its hooks take numbers and match on
  constants the generator now writes beside each enum: `<Machine>State::ID_<variant>`, `<Machine>History::ID_<variant>`
  and `<Machine>Event::ID_<variant>` (with `<Machine>Event::ID_Null`), each the variant's discriminant as a
  `StateId`, `HistoryId` or `EventId`. The enums, their variants and discriminants, and every method of `Engine<P>`
  that takes or returns them are unchanged.
- **A hand-written `StatePolicy`** fails to compile once, with `E0053` (an incompatible type for the trait) at each of
  five hooks. Each takes the number the engine's tables use, where it took the machine's enum:

  | hook | was | is |
  |---|---|---|
  | `bind_current_event` | `event: Self::Event` | `event: EventId` |
  | `first_enabled_transition` | `state: Self::State, event: Self::Event` | `state: StateId, event: EventId` |
  | `execute_entry_actions` | `state: Self::State` | `state: StateId` |
  | `execute_exit_actions` | `state: Self::State` | `state: StateId` |
  | `execute_history_default_content` | `history: Self::History` | `history: HistoryId` |

  The other parameters, the return types and every other item of the trait are unchanged. `StateId`, `EventId` and
  `HistoryId` are `sce_rust_runtime`'s, which a hand-written policy already imports for `state_id` and `event_id`.
- **The body of a changed hook** is written one of two ways:
  - The smallest change converts at the top of the hook and keeps the `match` as it was:
    `let state = Self::state_of(state);`, `let event = Self::event_of(event);`,
    `let history = Self::history_of(history);`. `event_of` and `history_of` are new provided methods beside
    `state_of`, reading the policy's `EVENTS` and `HISTORIES`. This keeps one indexed load for each call, now in the
    policy where the engine used to make it.
  - The form the generator writes matches on the numbers and converts nothing. The policy's enums are `#[repr(u16)]`
    with each discriminant the number `state_id` and `event_id` already answer, so a constant per variant,
    `const ID_IDLE: StateId = StateId(MyState::Idle as u16);` in an `impl MyState` block, is the number, and
    `match state { MyState::ID_IDLE => ..., _ => None }` and `event == MyEvent::ID_GO` read as before. A hook that needs
    the enum somewhere (a name to log, a typed payload) converts there.
- **The null event** reaches `bind_current_event` and `first_enabled_transition` as its number, the tables'
  `null_event`. A comparison with `Self::null_event()` becomes one with that number: `Self::TABLES.null_event`, or the
  policy's own constant for its null variant.
- **`Engine::note_payload_reading(event, reading)` takes an `EventId`**: the number `bind_current_event` is handed,
  passed on as it is.
- A policy type that has an inherent associated function named `event_of` or `history_of` keeps it, and inside the
  policy `Self::event_of` names that one; the trait's is `<Self as StatePolicy>::event_of`.
- Where a run ends is decided by the runtime from the tables: entering a `<final>` child of `<scxml>` ends the run
  whatever a policy's entry hook does, and `Engine::terminal_state` and `is_in_final_state` answer as before. A
  hand-written `helpers::microstep::Behaviour` needs nothing; `helpers::microstep::Entered` has a new field,
  `ended_in`; only the runtime builds one, and code that reads its other fields is unchanged.

## A Rust policy's hooks are handed the data of the event being processed (ADR 0124)

Landing: the commits that add this section. The committed Rust machines under `sce-specs` change; a consumer
regenerates every Rust machine it generates.

- **A generated machine** is regenerated. What a host calls is unchanged, and three things are added:
  - `<Machine>EventData<'e>` (or `<Machine>EventData` when nothing in it borrows), the data of the event being
    processed as every guard, `<sce:arg>` and transition content reads it, with a `None` and one variant per event
    that carries a typed payload. `<Machine>Payload::data()` reads an owned payload as one.
  - For each such event of a schema of entries, `<Machine><Event>Ref<'e>`: one public member per field, a text as
    `&'e str`, a byte string as `&'e [u8]`, an optional one as the optional of that, every other value as the
    payload struct holds it. `<Machine><Event>Payload::data()` reads the payload as one. An event whose schema holds
    a composition is read through `&'e <Machine><Event>Payload`.
  - On `<Machine>Inject`, beside `raise_<event>(payload)`, `process_<event>_with(event_data)`, which processes the
    event now with its data lent for that call alone.
- **A host that decoded a received message into a view** (ADR 0049) lends it instead of copying it into its own
  state: it fills the event's `Ref` from the view's accessors, which borrows the view's bytes, and calls
  `engine.process_<event>_with(...)`. Every guard, act and transition content that reads `_event.data` while the
  event is `_event` reads those bytes in place; the borrow ends when the call returns, which the compiler holds. An
  event queued ahead of it, an internal event it raises, and an event the call's budget of external events leaves
  queued are handed their own data, the last as a delivery that carries none.
- **A hand-written `StatePolicy`** fails to compile once: it names two new items, and five hooks take one more
  parameter.

  | item | add |
  |---|---|
  | `type EventData<'e>` | `type EventData<'e> = ();` for a policy whose events carry no data |
  | `fn event_data` | `fn event_data<'a>(_held: &'a CurrentEventData<'_, Self>) -> Self::EventData<'a> {}` |
  | `first_enabled_transition` | `event_data: Self::EventData<'_>` after `event` |
  | `execute_transition_content` | `event_data: Self::EventData<'_>` after `transition` |
  | `execute_entry_actions` | `event_data: Self::EventData<'_>` after `state` |
  | `execute_exit_actions` | `event_data: Self::EventData<'_>` after `state` |
  | `execute_history_default_content` | `event_data: Self::EventData<'_>` after `history`, where it is overridden |

  `CurrentEventData` is `sce_rust_runtime`'s. A policy whose events carry a payload names how its hooks read it:
  `type EventData<'e> = &'e MyPayload;` (or a type of borrowed parts) and
  `match held { CurrentEventData::Queued(payload) => payload, CurrentEventData::Lent(data) => *data }`.
- **Lent data meets the door a wire delivery meets.** `StatePolicy::admit_event_data(event_data)`, provided and
  admitting everything, holds what a host lends to what `lift_event_payload` holds the same data to; a generated
  machine holds each text and byte string to its bound there, and a refusal is answered as a lifted one is
  (`error.execution` in its place, or dropped and counted). A hand-written policy whose data has a bound its type does
  not hold writes it, answering `sce_rust_runtime::LentBreach::within(field, held, bound)`: one signature on every
  profile (`-> Result<(), LentBreach>`), which a `std` build words as the lift does.
- **`populate_event_payload` is gone.** The engine no longer copies a payload into the policy; a hook reads it from
  its `event_data`. A policy that stored the payload in a field reads the argument instead.
- **`lift_event_payload` takes the payload it fills** and no `self`:
  `fn lift_event_payload(event: Self::Event, data: &str, payload: &mut Self::Payload) -> Result<(), PayloadRefusal>`.
  A caller that asked a policy for a refusal calls `MyPolicy::lift_event_payload(event, data, &mut Default::default())`.

## A shift is its exact result reduced to its width for every count, and a count below 0 fails

Landing: the commits that add this section. The committed generated trees and the goldens of every backend whose
expressions shift by a count that is not a literal below the width change. A consumer regenerates its forge code.

- **A shift by a count at or past the width has a value** (SCE_FORGE.md §3.4.1, "The width of a shift"): `x << n` is
  0, `x >> n` is 0 or -1, `x >>> n` is 0. A Rust consumer's generated shift whose count is not known below the width
  is `<type>::checked_shl(x, n).unwrap_or(0)` and its kin, where it was the operator, which panicked in a debug
  build; a C or C++ one calls the forge runtime's `sce_forge_wrapping_shl_<width>` or `SCE::Forge::Wrapping::shl`
  (both in `sce/forge/algorithm.h`, which such a file now includes), a Kotlin one `SceWrapping.shl`, a Python one
  `sce_algorithm.<width>.wrapping_shl` or `wrapping_ushr`. Each new name is in the forge runtime of its language.
- **A Rust algorithm that declares no `may-fail` prints a shift by a count that is not a literal, and that the analysis
  proved below the width, through `sce_forge_runtime::algorithm::proven::shl` or `shr`** (`proven::shl::<i32, _>(s,
  n)`, the count at its own type), so the crate may deny `clippy::arithmetic_side_effects` with no `allow` for it.
- **An algorithm that declares no `may-fail` and shifts by a count its analysis cannot prove at least 0 is refused**
  (`algorithm/undeclared-integer-failure`, "`x << k` can shift by a count below 0 (int32)"): guard the count
  (`k >= 0`), give it an unsigned type, or declare `may-fail`. A `may-fail` one fails such a count `out-of-range`
  through the runtime's new checked shifts (Rust `sce_forge_runtime::algorithm::shl`, `shr`, `ushr`), and a
  `<sce:const>` fold that meets one refuses the build (`algorithm/const-integer-failure`).

## A Rust policy's hooks are handed the engine's state apart from the policy (ADR 0131)

Landing: the commits that add this section. The committed Rust machines under `sce-specs` change; a consumer
regenerates every Rust machine it generates.

- **A generated machine** is regenerated, and what a host calls is unchanged: `Engine<P>` dereferences to
  `EngineState<P>`, which holds every method of the engine that does not need the policy, so
  `engine.raise_external(..)`, `engine.set_clock(..)`, `engine.get_active_states()` and the rest are called on the
  engine as before.
- **A hand-written `StatePolicy`** fails to compile once, with `E0053` at each hook it implements that takes the
  engine. The parameter's type is the engine's state:

  | was | is |
  |---|---|
  | `engine: &mut Engine<Self>` | `engine: &mut EngineState<Self>` |

  The hooks are `bind_current_event`, `first_enabled_transition`, `take_transition`, `execute_transition_content`,
  `execute_entry_actions`, `execute_exit_actions`, `execute_history_default_content`, `initialize_data_model`,
  `execute_pending_invokes`, `restart_invoke`, `resume_child`, `start_owed_child_meshes`,
  `execute_finalize_for_child_event`, `forward_to_autoforward_children`, `tick_children`, `deliver_to_invocation` and
  `deliver_to_child_session`. `EngineState` is `sce_rust_runtime`'s. A body is unchanged: every method a hook calls on
  its engine is the state's.
- **A host-run invocation is started from a hook** as `Engine::perform_host_invoke(self, engine, request)`, where it was
  `engine.perform_host_invoke(request)`: the engine names the session that starts it by asking the policy, which the
  hook holds as `self`.
- **`Engine::send_to_target(policy, engine, ..)`** takes the state as `engine`, which is what a hook holds.
- **`sce_rust_runtime::helpers::invoke_processing::drain_and_raise_child_events` and `raise_done_invoke`** take
  `&mut EngineState<P>`, which is what a hook holds.
- **A path to a method of the state** is spelled through the state: `EngineState::raise(&mut engine, event)`, where it
  was `Engine::raise(&mut engine, event)`. A method call (`engine.raise(event)`) is unchanged.
- **An extension trait a consumer implements for `Engine<P>`**, as the generated `<Machine>Inject` is, is found before
  the state's methods: a trait method with the name of a method of `EngineState` is the one `engine.<name>(..)`
  reaches, where the engine's own method was. The state's is then spelled `EngineState::<name>(&mut engine, ..)`.

## A Rust decode reads a gated count or length as the value it holds, and a gated length gates its field alike

Landing: the commits that add this section. No committed generated tree changes; the Rust codec goldens do. A
consumer regenerates its Rust codecs.

- **A codec whose `sce:length-field` sibling carries a `sce:present-if` must gate the field it measures with the
  identical predicate, or it is refused** with `validation/attribute-rule-violated` on `sce:present-if`, as a
  repeat's count already was. A field gated apart from its length, or not gated at all, would be read with no length
  where the length's gate is off: the Rust decode stopped there on an `unwrap`, C++ on `value()`, Kotlin on `!!`.
  A document that gated them alike, which every fixture of this repository does, is unchanged.
- A generated Rust decode opens a gated repeat on its count's value, `if let Some(_n) = count`, and a gated
  length-ref field on its length's, `if let Some(_len) = len`, where it tested the gate and then took the value
  with `expect` or `unwrap`. The gate is tested once.
- A branch of a Rust decode its own gates leave no frame to take is answered as a refusal, where it was an
  `unreachable!` or an `expect`: `CodecError::PresentIfMismatch` where a chain or an arm contradicts the gates,
  `CodecError::InconsistentSource` where two lists of one count differ, `CodecError::UndeclaredEnumValue` for a
  variant's tag outside arms that cover its domain. No frame reaches any of them. A decode then holds no panic whose
  message is formatted, so a bare-metal image whose panic handler reads no message does not carry the formatting
  machinery for one. A build that measures its size reads it again after it moves its pin.
- The Rust runtime's engine reads a state, an event or a history by its number, a table's list and an event queue's
  ring with no index operator and no remainder: a number past its table stops at the one cold call a row read past
  its table stops at, a queue's ring wraps its head by one comparison, and `SceCursor::peek_slice` and
  `into_written` read through `get`. Nothing a consumer calls changed.

## A Rust sink stores a byte itself and is handed a VLE in one write

Landing: the commits that add this section. No committed generated tree or golden changes; only the Rust forge
runtime does, and a codec writes the bytes it wrote.

- **`SceSink::write_u8` is required.** An implementor of `SceSink` outside the tree that did not write it fails with
  `E0046` ("missing `write_u8`"). Store the byte in place (`buf.push(b)`, or the slot at the position and the position
  moved on), refused as `write_bytes` refuses a write of one byte; `self.write_bytes(&[b])` builds, and is the general
  copy of one byte this removes.
- **The provided VLE write hands `write_bytes` the whole encoding in one call**, where it called `write_u8` once a
  byte. A sink that keeps the provided `write_vle_*` sees one write of the exact length; the bytes are the same. A sink
  of bounded room whose `write_bytes` refuses a write it has no room for, writing nothing, now refuses a VLE whole,
  its position where it was, as `SliceSink` does; it wrote the bytes that fit before refusing.

## What enables a Rust machine's transition is a row of its tables (ADR 0127)

Landing: the commits that add this section. The committed Rust machines under `sce-specs` change; a consumer
regenerates every Rust machine it generates.

- **A generated machine** is regenerated, and nothing a host calls changes. Its tables gain `selection`, the rows
  that say which of each state's written transitions each event enables, and its policy no longer writes
  `first_enabled_transition`: the runtime's one selection reads the rows for every machine of a program and asks the
  policy only `guard_holds(transition, event_data, engine)`, which a machine with a guard writes; its `engine` is
  `&mut EngineState<Self>`, as every hook's (ADR 0131). The event enum, its numbers and `EVENTS` are unchanged.
- **Tables written by hand** (`DocumentTables { .. }`) fail to compile once, with `E0063` (a missing field): they add
  `selection: None`. Their machine answers the selection itself, as before, so a hand-written `StatePolicy` keeps
  its `first_enabled_transition`. `StatePolicy::first_enabled_transition` now has a default, which stops the program
  with a message at the first selection, so a policy of tables with no rows that does not write it is found the
  first time it runs.
- **A hand-written `helpers::microstep::Behaviour`** needs nothing: `guard_holds` is a new provided method, which the
  runtime asks only of tables that carry rows.

## A Rust chain is read by one routine of the runtime (ADR 0136)

Landing: the commits that add this section. The Rust codec goldens and every committed tree of generated Rust codecs
change; a consumer regenerates its Rust codecs. No frame decodes differently.

- **A generated decode reads each `<sce:tlv-chain>` by `codec::read_chain_into`**, and a view scans it by
  `codec::walk_chain`: one out-of-line function of the runtime, instantiated at the chain's rule, where each codec held
  a loop of its own. The rule is a type each codec declares beside the chain, `{Codec}{Field}Chain`, implementing
  `ChainEnds` and `ChainRule` (and `ChainScanRule` for its view): every part of it is called by name, so a bare-metal
  image's call graph has no indirect call in a chain's read. A consumer that names no chain's rule changes nothing; a
  build that measures its size or its stack reads them again after it moves its pin.
- **`codec::push_keeping` takes the kinds the gates ask for as a type**: `push_keeping::<L, Asked>(list, entry, &mut
  full)`, `Asked: EntryKinds<L::Entry>`, in place of a slice of tests. A call written by hand outside the tree fails
  with `E0061` (three arguments, not four): drop the slice and name `NoKinds` where it was `&[]`, or a type that
  implements `EntryKinds` (`COUNT`, and `is(entry, kind)` for each kind by its place) where it held tests.
- **`ListWalk` is implemented by `read_with`**: `fn read_with<'b, H: ChainHook>(reader: &mut SceReader<'b>, args:
  &[u8; K], hook: &mut H) -> Self::Entry<'b>` is the required method, and `read` is provided (`read_with` with
  `()`). A walk written by hand outside the tree fails with `E0046` (missing `read_with`): rename its `read` to
  `read_with`, add the `hook` parameter, and hand it to the entry's own `read_with` where the entry holds a chain.
  A `read` kept beside it overrides the provided one, which a walk of the list calls and the scan of a chain does not.
- **The function that reads a codec's body is `#[inline(never)]`**: the eager `read_into` of a codec that reads into
  its destination (`read` of one built as a value) and a view's `read_with`. A dispatching variant calls one function
  per arm, and a body several codecs embed is one function. Nothing a consumer calls changes. A build that wants
  every read of a frame inlined into one function generates with `generate --inline-decode`
  (`ForgeCompileOptions::inline_decode`), which marks them `#[inline(always)]`, and measures the image before keeping
  it.

## A Rust body read is out of line only where its set reads it twice (ADR 0137)

Landing: the commits that add this section. The Rust codec goldens and every committed tree of generated Rust codecs
change; a consumer regenerates its Rust codecs. No frame decodes differently.

- **The function that reads a codec's body carries `#[inline(never)]` only where the generated set reads the body
  from two sites or more**, and no attribute where it reads it from one, which leaves it to the compiler. The set is
  counted where it is generated: `generate --with-imports` counts the documents it walks. A build that generates its
  codecs one document at a time counts its set once with
  `sce_build::forge::body_reads::BodyReadSites::of_documents(&documents, &include_dirs, |_| views)` and sets the
  answer as `ForgeCompileOptions::body_reads` on each generation; without it, no body read carries the attribute,
  and a body several codecs embed is the compiler's to copy. `--inline-decode` still marks every body read
  `#[inline(always)]`.
- **A view's `decode`, and an eager codec's built as a value, is `cursor.read_frame(|cursor| Self::read(cursor))`**:
  no default is built first. Nothing a consumer calls changes.
- **`SceCursor::read_frame` answers what its read returns**, `Result<T, CodecError>`. A call written by hand whose
  closure returns `()` compiles as before; one that kept a value in a captured local can return it instead.
- A build that measures its size or its stack reads them again after it moves its pin: the refusal of a read is a
  call of `SceReader::fail`, a ZInt longer than a byte a call of the reader's one longer read, and every decode's
  verdict one function of the runtime.

## A Rust build names the codecs whose body reads are inlined (ADR 0139)

Landing: the commits that add this section. No golden and no committed tree of generated code changes; a build that
names no codec generates what it did.

- **`ForgeCompileOptions::inline_decode` is `sce_build::forge::body_reads::InlineDecode`**, not a `bool`: `None`
  (the default), `Every` (what `true` was, `generate --inline-decode`), or `Codecs(hot)`. A library build that set
  `inline_decode: true` fails with `E0308` (mismatched types): set `InlineDecode::Every`.
- **A build names the codecs on its hot path**, by the `name` of each codec's document: `generate --with-imports
  --inline-decode-for <codec>[,<codec>...]`, or, through the library, `let hot = sites.hot_codecs(names)?` on the
  count `BodyReadSites::of_documents` returned, and `InlineDecode::Codecs(hot)` with `body_reads: sites` on each
  generation. The body reads of the codecs named, eager and view, are `#[inline(always)]` whatever their sites;
  every other keeps the rule of ADR 0137. A name that is no codec of the set is refused
  (`codegen/inline-decode-codec-not-in-set`) before anything is generated. A build measures its image and its hot
  path after it names them.

## A Rust read is hot by its site, and a hot body is printed in forms held in place (ADR 0140)

Landing: the commits that add this section. No golden and no committed tree of generated code changes; a build that
names no codec generates what it did, and `--inline-decode` prints what it printed.

- **What `--inline-decode-for` names changed meaning**: the codecs named are the roots of the hot path, and every codec
  a hot body reads is hot too. A hot codec is printed with forms held in place, `#[inline(always)]`
  (`read_into_inline`, `read_inline`, `read_with_inline`), which every hot site calls; its `read_into`, `read` and
  `read_with` stay, each a call of its form held in place, placed by the cold sites alone. A hot body reads its ZInts by
  `SceReader::read_vle_u16_inline` and its widths, so a build generates against a runtime that has them. A build that
  named a codec only to inline it at a cold site measures again: cold sites now call the entry point.
- **A codec may be named by the alias an import gives it** as well as by its document's stem. A name that is the stem
  of one codec and an alias of another, or an alias of two, is refused (`codegen/inline-decode-codec-ambiguous`): name
  the codec by its stem.
- **Library builds**: `HotCodecs::contains` is `HotCodecs::named`, beside `is_hot` and `sites_of`;
  `InlineDecode::inlines` is replaced by `InlineDecode::forms(codec, &sites)`, which answers `BodyReadForms`. Every
  document of the set is generated with the same `InlineDecode::Codecs` and the same `body_reads`: a hot body calls
  the forms held in place of the codecs it reads, which their own generation prints only under the same names.

## A Rust view hands its chain hook to a body a length bounds (ADR 0130)

Landing: the commits that add this section. The Rust golden of `codec_zenoh_decl_ext_keyexpr` and every generated Rust
view that embeds a body under `sce:length-from` change; a consumer regenerates its Rust codecs. A frame read without a
hook decodes as before.

- **A view reads a body a length bounds with its chain hook**: `cursor.within(n, |_inner| Body::read_with(_inner,
  _hook))`, where it read `Body::read`, which showed the hook nothing. A consumer that reads a frame with `decode_with`
  or `read_with` is now shown every entry of a chain inside such a body, as it is shown every other chain of the frame,
  and an entry its hook refuses there is the frame's refusal (`CodecError::ChainEntryRefused`), where the frame decoded
  before. A consumer that judged those entries by walking the body after the decode judges them in the one read.
- **A hot view has no `read_inline`**: the form held in place without a hook that ADR 0140 printed for a view read
  within a length is gone, since that site reads `read_with_inline` with the hook. A call written by hand fails with
  `E0599` (no function `read_inline`): call `read_with_inline(cursor, &mut ())`.

## A Rust list names its entry's one walk whatever codecs the build names hot (ADR 0140, amended)

Landing: the commits that add this section. No golden and no committed tree of generated code changes; a build that
names no codec generates what it did.

- **`{Codec}InlineWalk` is gone**: a list a hot body holds names its entry's one walk, `{Codec}Walk`, as the same
  list of a cold view does, so `ListView<'a, {Codec}Walk, K>` names the list of every view of a set generated with or
  without `--inline-decode-for`. A consumer that wrote `{Codec}InlineWalk` writes `{Codec}Walk`; one that held a
  list a cold read gave where a hot view holds one compiles again.
- **The walk of a hot entry reads it held in place**: where the entry codec is in the build's hot closure, `{Codec}Walk`
  reads each entry by `read_with_inline`, whichever view holds the list, so a walk of the list on the consumer's hot
  path makes no call per entry. A build measures its image again where it walks lists of hot entries off its hot path.
- **A hot codec's module writes `{Codec}ColdScanWalk`**, `pub(super)`, the walk a cold view scans a chain of it by;
  no list names it, and a consumer does not.

## A cold read of a hot Rust body expands no hot body (ADR 0140, amended again)

Landing: the commits that add this section. No golden and no committed tree of generated code changes; a build that
names no codec generates what it did.

- **The entry points of a hot codec are its body, read cold**: `read_into`, `read` and `read_with` of a codec in the
  hot closure read what it holds by their entry points and its ZInts by the reader's out-of-line read, where they were
  one call of the form held in place. A consumer that called an entry point of a hot codec on its hot path, rather than
  decoding through a hot parent, calls the cold form: it measures again, or names that codec's parent hot.
- **The walk of a list reads by the entry point at every site**: `{Codec}Walk` reads each entry by `read_with`, the
  entry codec hot or not, where the previous amendment read a hot entry held in place. A consumer's walk of a list of a
  hot entry makes one call per entry; a build that walked such lists on its hot path measures again.
- **`{Codec}ColdScanWalk` is gone**; a hot codec's module writes `{Codec}HeldWalk`, `pub(super)`, the walk a hot body's
  form held in place scans a chain of it by. A hot body's module writes private `{Codec}{Field}HeldWalk` and
  `{Codec}{Field}HeldChain` for its own chains. No list names any of them, and a consumer does not.

## A Rust body bounded by a length takes the length in its field's own type (ADR 0128, amended)

Landing: the commits that add this section. The Rust goldens of the codecs that bound a body by a length change by
the one argument below; nothing else a consumer compiles against does.

- **`SceReader::within` takes `impl WireLength`**, where it took `usize`: the length as its field holds it, an
  unsigned or signed integer of any width. Generated code passes the field as it is (`cursor.within(total_length, ..)`,
  where it wrote `total_length as usize`). A consumer that calls `within` by hand with a `usize` compiles as it did
  (`usize` is a `WireLength` too); an integer literal still compiles.
- **A length the target cannot hold is refused**: a negative length of a signed field, or one past a 32-bit
  `usize`, is `CodecError::LengthOutOfRange`, where it was cut to its low bits and the frame read another body. On a
  64-bit target an unsigned length decodes as it did.

## A machine says facts into an event journal, and a deployment declares it (ADR 0114, step 3)

Landing: the commits that add this section. Every committed tree generated from the Rust templates changes its
template digest (`send.rs.jinja2` gained the journal arm); no generated machine's behaviour changes for a document
that says no fact.

- deploy.yaml takes `journal:` and `follows:` on a machine and `streams:` at the top level
  (`docs/SCE_ACCEPTED_SUBSET.md` section 2.8), with the codes `mesh/deploy-invalid-journal` and
  `mesh/codegen-journal-mismatch`. A `DeployConfig` literal adds `streams: BTreeMap::new()`; a `match` over
  `DeployError` or `CodegenError` names `InvalidJournal` and `JournalMismatch`.
- A statechart says a fact with `<send type="sce:journal">`, holds a variable to the facts with
  `sce:from="journal"` (`validation/journal-value-assigned`), and an event schema marks its valid time with
  `sce:valid-time="from"` (section 2.15). A `ForgeField` literal adds `valid_time: false`, a `Variable` literal
  `from_journal: false`, and a `match` over `ValidationError` names `JournalValueAssigned`.
- `sce_rust_runtime::journal::JournalEntry` is an entry a machine made (`schema`, `revision`, `data`,
  `valid_ms`, the fields of `sce_rust_session_store::Fact`); `EngineState::take_journal` takes the ones made since
  the last take, which a host appends with the write of the checkpoint that holds them (`Write::journal`). A machine
  that says a fact needs the runtime's `record-cbor` feature. `mesh::topology::resolve_keyed_pool_following` keys a
  pool by the entries it follows too.
- A statechart reads a page of the event journal with `<invoke type="sce-host-journal-read" sce:journal="m"`
  (or `sce:stream="s"`) `sce:entries="U">` (section 2.15), with the codes `validation/journal-read-schema` and
  `mesh/codegen-journal-read-refused`; a `match` over `ValidationError` or `CodegenError` names `JournalReadSchema`
  and `JournalReadRefused`. The library holds `sce:std/host/journal_read_request.scxml` and
  `journal_read_result.scxml`. `sce_rust_host_features::NamedBounds` has `journal_page` and `journal_page_bytes`
  (a literal that names every field adds both, or ends in `..NamedBounds::LIBRARY`); `TYPES` holds 28 operations;
  `ReferenceHost::set_journal_store` gives the host the store it reads; the crate now asks for the runtime's
  `record-cbor` feature. `sce_rust_metrics::HostOperation` has `JournalRead`, and so does the C++
  `SCE::Metrics::HostOperation` (`tests/metrics/metric_names.json` lists it). A generated machine that reads a
  page calls `sce_rust_runtime::journal::open_page` (feature `record-cbor`).

## A request of an instance under `key` signs a value of the freshness step its server gave it (ADR 0117 D4)

Landing: the commits that add this section (ADR 0117 step 3). A consumer regenerates its Rust peer tables, whose
`https` accepting links gain `fresh_ms`; no committed generated tree holds one, and no generated machine's behaviour
changes.

- deploy.yaml takes `fresh_ms` on the accepting side of an `https` binding beside `authenticator: key`, required on
  the binding of an open machine and refused on any other (`mesh/deploy-invalid-instances`,
  `mesh/topology-invalid-binding-field`); SCE_MESH.md section 22.9 gives its meaning.
- Rust `PeerLink::HttpsAccept` has `fresh_ms: Option<u32>`. A generated table has it; one written by hand adds
  `fresh_ms: None`, and a pattern that names every field names it.
- The Rust https server's `ServerSettings` has `fresh: Option<Duration>`, `None` from `Default`; a literal that names
  every field adds `fresh: None`. Under `Authenticator::Key` and a step, every answer carries `Sce-Mesh-Fresh`, and a
  request that signs no value of the present step or the one before is answered `401` with
  `WWW-Authenticate: SCE-Signature error="use_fresh"`.
- `ResponseSigner::sign(digest, epoch, first, fresh, answered)` takes the value a `200` gives (`None` for none) before
  the request it answers, and `ResponseSigner::sign_refusal` and `signature::verify_refusal` sign and verify the
  refusal. A request signature covers `sce-mesh-fresh` when the request carries one; one that carries none signs the
  bytes it signed before, so the C++ client and the vector of `tests/mesh/https_signature_cross_language.json` are
  unchanged. `sce_rust_mesh::https::freshness` holds the server's `Freshness` and the header's name.

## A pool writes and follows the event journal, and a session is its machine and its key (ADR 0114, step 4)

Landing: the commits that add this section. Every committed tree generated from the Rust templates changes its
template digest (`mesh_peers.rs.jinja2` writes `follows:`); a generated keyed pool that follows nothing compiles as it
did, with `follows: Follows::NONE`.

- **A session is its machine and its key.** `SessionStore::machine` names the machine a handle keeps the sessions of;
  it answers the empty name unless the store keeps several apart, and a store or a wrapper of the consumer's own
  compiles as it did (a wrapper forwards it, as `Sealed` does). `MemoryStore::of_machine` and
  `SqliteStore::of_machine` give a handle of another machine on the same store; `SqliteStore`'s layout is 12, and a
  file of layout 1 to 11 is brought to it when opened, its sessions the empty name's; a build before this one refuses
  a file of layout 12. `Sealed` binds a session's record to a named machine as well as its key.
- **`JournalStore` has two more methods**, `read_through` and `keep_read`, the mark of a reader kept by its name: a
  journal store of the consumer's own implements both, held to `journal_conformance::a_reader_keeps_how_far_it_read`.
  `conformance::a_session_is_its_machine_and_its_key` holds a session store to the machine rule, given two handles.
- **The pool writes facts and follows journals.** `SessionMachine::take_journal` hands the pool what a run said (the
  generated machine's `EngineState::take_journal`, which `served::ServedMachine` calls); it answers nothing by
  default. `Pool::follow_from` gives a pool the journal store it follows, and the host calls `Pool::follow` on its
  schedule and runs the keys it answers. A pool is refused over a handle of another machine
  (`PoolConfigError::StoreOfAnotherMachine`), and a `match` over `PoolError` names `Unfollowed`. `peers::Sessions`
  has `follows: Follows` (a literal adds `follows: Follows::NONE`), and `checkpoint::Checkpoint` has `followed`, the
  position each followed journal was taken in through (a literal adds `followed: BTreeMap::new()`; the JSON member is
  written only when it holds one). `sce-rust-mesh` now asks for the runtime's `record-cbor` feature.
- **The build.** `mesh::topology::KeyedPool` has `follows` and `followed` (a literal adds both, empty), and
  `forge::journal::entry_record` answers the description an entry of an imported event is read by. A machine that
  follows a journal whose document has a top-level `<final>` is refused (`mesh/codegen-journal-mismatch`).

## A Rust map may keep its slots in memory its host lends, and names the slot of each entry (ADR 0154)

Landing: the commits that add this section (ADR 0154, step 2). No committed generated tree changes; the generated Rust
of an algorithm that holds a map changes where it is generated again (below).

- `sce_portable_bytes` and `sce_rust_runtime` export two more map storages, `Lent<'a>` (the slots, no index) and
  `LentIndexed<'a>` (the slots and the index's cells), and what a host builds their runs from: `LentSlot<K, V>`,
  `LentIndexedSlot<K, V>` and `LentCell`, each with `EMPTY` and `empty()`. `BoundedMap::<K, V, N, Lent<'_>>::over(seed,
  &mut slots)` and `BoundedMap::<K, V, N, LentIndexed<'_>>::over(seed, &mut slots, &mut cells)` (and `BoundedSet`'s)
  build the empty map over the runs; its limit is `slots.len()`, at most `N`, and `cells` holds at least twice as
  many. A run past the bound or cells too few are refused with `LendRefused`. Name the storage in the path
  (`BoundedMap::<_, _, N, Lent<'_>>::over`): both lent storages have an `over`.
- `BoundedMap::limit()` answers how many entries the map may hold, `N` or the slots lent; a put of an absent key at
  the limit answers `PutOutcome::Full`.
- `MapSlot { index, generation }` (`#[repr(C)]`) names the slot an entry of a lent map is held in until it is
  removed: `put_slot(key, value)` answers `(PutOutcome, Option<MapSlot>)`, `slot_of(key)`,
  `MapCursor::<u32>::slot()` and `at_slot(slot)` (`None` for a slot freed since, or taken again by another entry).
  They exist where `MapStorage::Generation` is `u32`, in `Lent` and `LentIndexed` storage; a position of a lent map
  is `MapCursor<u32>`, and `key_at` of one whose slot was freed and taken again panics.
- **What stays as it was.** `Inline`, `Heap` and `Linear` keep no generation (`MapStorage::Generation = ()`): their
  slots and their positions (`MapCursor`, now `MapCursor<G = ()>`, the default naming the one it was) are the size
  they were, `clear()` gives the slots back, a clone copies the slots and the index as they stand, and `put` answers
  as before. Code that names `MapCursor` for a map of those storages compiles unchanged.
- `Clone` of a map or a set is implemented for a storage that holds its own slots, `S: MapStorage<Owned = S>`
  (`Inline`, `Heap`, `Linear`); code generic over `S: MapStorage` that clones a map writes `to_owned_storage()`,
  which copies into `S::Owned` (`Linear` for `Lent`, `Inline` for `LentIndexed`, the storage itself otherwise), or
  states that bound. `widened_map`, `map_from_saved`, `set_from_saved` and `SavedValue` for a map or a set state it
  too; a lent map's saved form is written by `map_to_saved`, and a host restores a lent map by clearing it and
  putting the entries of the map `map_from_saved` reads.
- A generated Rust algorithm takes a lent map where it took any storage. A map it builds for itself is kept in
  `<S0 as MapStorage>::Owned` and a walk whose body writes its map walks `to_owned_storage()`: for a caller that
  lends `Inline`, `Heap` or `Linear` that is the storage and the copy it was before.

## A Rust map key is a sequence of atoms, compared and hashed through one function of its type (ADR 0108, amended 2026-11-28)

Landing: the commits that add this section. The committed generated trees that make a record or an enum a key
(`backends/rust/runtime/generated`, `backends/rust/mesh/src/generated*`) change; regenerate a tree of your own that
holds a record or an enum key.

- `MapKey` is two functions, `atoms(&self) -> usize` and `atom(&self, at: usize) -> KeyAtom<'_>`, where it was
  `feed_key(&self, &mut dyn KeyFeed)`. `KeyFeed` is gone; `KeyAtom` (`Integer(i128)`, `Truth(bool)`, `Bytes(&[u8])`)
  and `FieldAtoms` are exported from `sce_portable_bytes` and `sce_rust_runtime`.
- A key written by hand implements the two: a leaf answers `1` and its one atom; a record answers the sum of its
  fields' `atoms` and `FieldAtoms::at(at).field(&self.a).field(&self.b).atom()`, naming the fields in the order its
  schema declares them, as a generated record does.
- A lookup compares two keys atom by atom through calls the compiler resolves for the key's type, so two integer
  keys are compared as integers and two texts as byte strings; nothing is called through a pointer and no key's bytes
  are counted first. The hash is the same bytes it was, so no seed, saved form or order changes. Two atoms of
  different kinds are never one key (an eight-byte `bytes` key and an integer no longer can be, which no document
  could write).

## A generated Rust algorithm searches a map once for a key it would search again (ADR 0161)

Landing: the commits that add this section. No committed generated tree changes; the Rust of an algorithm that tests,
reads and puts one key of a map changes where it is generated again.

- `sce_portable_bytes` and `sce_rust_runtime` export `MapFound<G, H>`, what `BoundedMap::find(&key)` and
  `BoundedSet::find(&key)` found: the key's position, or its absence with the stamp an insert of it keeps.
  `value_found(&found)` reads through it, `put_found(&mut found, key, value)` (a set's without the value) puts through
  it with no search of its own, and `found.is_found()` says whether the key was held. The reads module
  (`sce_portable_bytes::map`) gains `found_holds`, `found_value`, `found_value_cloned`, `found_held` and
  `found_held_cloned`.
- A generated Rust algorithm that searches one map for one key more than once, with nothing between that can move the
  key's entry, declares `let sce_found_<n> = m.find(&k);` before the first search and reads and puts through it. What
  it answers, its outcomes and its failures are what they were.
- Nothing you call changes. A host that keeps a `MapFound` of its own keeps it only while nothing removes from the
  map, clears it or puts another key into it; a debug build asserts that where a put goes through it.

## A buffer pool is lent: a run-time count and length, the caller's storage, an index across an interface (ADR 0111 D4)

Landing: the commits that add this section. No committed generated tree changes; a consumer that generates a
buffer pool regenerates it, and one that drives a generated pool by hand changes its calls as below.

- **The storage type decides what a pool keeps** (ADR 0111 D4, the rule ADR 0154 gave a map). The pool over its own
  storage (Rust `Pool<Owned>`, C11 the header's static pool) keeps the layout, the function bodies and the calls it
  had before the lending: one state byte per slot, a handle that is the slot's number, `pool_acquire_for_encode()`
  and `link_arm_rx()` answering `Option` (C11: an invalid handle), `&mut` transitions, `Slot::idx()`, and
  `read`/`write` of `[u8; SLOT_SIZE]`; `Pool::new()` is now a `const fn`. A call written before the lending compiles
  unchanged. Only the lending type keeps the book and the generation, and no document declares which: one document
  gives both. A `shared` pool's own storage keeps the atomic book (below).
- **Rust, the lending type `Pool<Over<'a>>`.** `Pool::over(bytes, count, len)` makes it, over a `&'static mut` buffer
  the program owns as over any span. Every transition takes `&self`; `pool_acquire_for_encode(len, headroom)` and
  `link_arm_rx(len)` answer `Result<Slot<_, u32>, LendRefused>`; `read` and `write` hand out a slice of the lent
  length less its headroom; `link_arm_tx(pool, frame)` answers `Result<SlotIndex, Slot<CpuMut, u32>>`; and
  `Slot::index()`, `SlotIndex`, `into_index`, `reclaim`, `take_prefixed`, `lend`, `hold`, `release` and `lent` are
  its. `Slot` is `Slot<S, G>`, `G` the lending's generation, `u32`, or `()` for the pool over its own storage, which
  is the default, so `Slot<CpuMut>` names the handle it named before. `Pool<St = Owned>` is `Pool<St: Storage = Owned>`:
  `Storage`, implemented for every `SlotStore`, names the pool's `Book` and `Generation`. A consumer that adopted the
  first landing's lent calls on `Pool::new()` makes its pool `over` a buffer, and its calls compile as they did.
- **Rust, `shared`.** The pool over its own storage keeps the atomic book: `Owned` is a `SlotStore`, its transitions
  take `&self`, `with_count` makes it of a run-time count, and its handle carries the generation. On a target with no
  compare-and-swap it needs the `critical-section` crate.
- **C11, the lending type `<pool>_over_t`.** `<pool>_init_over(&pool, bytes, len, count, slot_len)` makes it, and every
  function of it takes it first and is named `<pool>_over_<op>`: `_over_pool_acquire_for_encode(&pool, len, headroom)`,
  `_over_link_arm_rx(&pool, len)`, `_over_link_arm_tx(&pool, &h, frame)`, `_over_count`, `_over_slot_len`,
  `_over_slot_capacity`, `_over_slot_index`, `_over_into_index`, `_over_reclaim`, `_over_take_prefixed`, `_over_lend`,
  `_over_hold`, `_over_release`, `_over_lent` and the seam and address functions. The header's static pool keeps
  `<pool>_slot_states` and the calls before the lending. The first landing's `<pool>_init`, `<POOL>_CALLER_STORAGE` and
  the static pool's lent calls are gone: storage the caller holds is a `<pool>_over_t`. C11: the lending form is
  `<pool>_over.h`, which includes `<pool>.h`; a program that lends includes it (`#include "<pool>_over.h"`), and one
  that does not includes `<pool>.h` alone, which includes, defines and declares what it did before the lending
  (`<POOL>_SHARING`, `<pool>_slot_index_t`, `<pool>_span_t` and `<pool>_lend_refused_t` are `<pool>_over.h`'s too).
- **C11, `shared`.** The static pool is a `<pool>_over_t` over the header's storage, its words atomic, behind the calls
  before the lending: `<pool>_pool_acquire_for_encode(void)` lends a whole slot. Its `<pool>.h` includes
  `<pool>_over.h` for that book, the one pool header that does. It links the `sce_atomic_*`
  intrinsics, or `_sce_critical_enter` and `_sce_critical_exit` on a target with no compare-and-swap.
- **Links.** A Rust link's `send` is `send<TxP: pool::TxPool>(&mut self, tx_pool: TxP, event)`: `&mut pool` for the
  pool over its own storage, as before the lending, and `&pool` for a lending one. A C11 link's
  `<link>_send_<row>(self, value)` encodes into the static pool's whole slot as before, and
  `<link>_send_<row>_over(self, &pool, value)` into a `<pool>_over_t`. The second is `<link>_over.h`'s, which includes
  `<link>.h` and `<pool>_over.h`: `<link>.h` includes `<pool>.h` alone, so a program that sends through the static
  pool includes nothing of the lending form; one that sends through a `<pool>_over_t` adds `#include "<link>_over.h"`.

  `<link>_send_<row>_over(self, &pool, value)` into a `<pool>_over_t`.

## A Rust tree of one session keeps no inbox directory (ADR 0084, amended 2026-11-28)

Landing: the commits that add this section. No committed generated tree changes, and no template does.

- **Nothing to change.** No signature, trait item or generated line changes: a hand-written `StatePolicy` gains no
  associated type, and a host that builds a tree by hand keeps calling `EngineState::share_tree_inboxes_with` (or
  `Engine::adopt_tree_inboxes`), which is now what opens the tree's directory.
- **What a post is answered stays as it was.** An ending posted through a handle and naming a session other than the
  handle's own is refused as `InboxRefusal::UnknownSession` in a tree no second session joined, as the directory
  refused it; one naming a session whose engine is gone is refused as `UnknownSession` whether a handle to that
  session's inbox is still held or not.
- **What a build of documents that start no child session links.** No directory, no hash map in an engine's tree, and
  no drop of an engine's own inbox that reaches its tree: a release library of such machines is smaller than at the
  landing before (about 2.2 KB in the measurement ADR 0084 records), and making an engine no longer draws the hash
  map's random keys.

## A port of proofs of a person says when it could not judge a proof (ADR 0116 D8, amended 2026-11-28)

Landing: the commits that add this section. No committed generated tree changes, and no template does.

- `IdentityProof::verify` returns `Result<Person, ProofError>`. `ProofError::Refused(ProofRefused)` is a proof judged
  and refused; `From<ProofRefused>` keeps an adapter's `?` on a refusal, and a `return Err(refused)` becomes
  `return Err(refused.into())`. An adapter whose identity provider does not answer (a code exchange that times out, or
  is answered `5xx`) returns `ProofError::Unavailable`, not `ProofRefused::Malformed`.
- `Proved` gains `Unavailable`, and `sce_rust_metrics::ServerShed` gains `IdentityProvider`
  (`identity_provider`); a `match` that names every variant of either names it. The server answers it `503` with
  `Retry-After`, as load shed, writes nothing, and the offer stands until `login_ms`: the instance sends the
  exchange again, and a refused proof is still `401` with `error="invalid_proof"`.
- The kit of `principal_conformance` judges each proof once and compares a refusal as
  `Err(ProofError::Refused(..))`; a harness's `proof` is called once for each judgement, so one that hands out an
  authorization code hands out another at each call.

## A transport sends to one member of a group, and a link to a relay carries a frame (ADR 0085 section 3.4)

Landing: the commit that adds this section.

- The transport port gains a method with no default: Rust `Transport::transmit_to(peer, member, bytes)`
  (`sce_rust_mesh::endpoint`), Kotlin `Transport.transmitTo(peer, member, bytes)` and Swift
  `Transport.transmitTo(peer:member:bytes:)`. A transport a consumer wrote implements it: it carries `bytes` to the one
  `member` of the group `peer` names, which reads them under the group's binding name. No default sends to the
  whole group, so a transport cannot inherit that cost without deciding it.
- Kotlin's `Transport` is no longer a `fun interface`: a lambda passed where a transport is expected becomes a class
  that implements both methods.
- A causal vector carries the optional key 22, `causal_partner`, and only the partner it names answers it, to the
  vector's sender alone (ADR 0085 section 3.4). A copy of an older build answers every vector it receives to the
  group, as before; the two interoperate, and the older one costs what it cost.
- A WebSocket or HTTPS client dials `<base>/sce-mesh/2/<client>` and writes each envelope inside a link frame
  (`stdlib/mesh/link_frame.scxml`: key 0 the version, key 1 the envelope, key 2 the optional member). A server serves
  `/sce-mesh/1/` bare as it was and `/sce-mesh/2/` framed, and answers `404` to any other version, so a relay older
  than this refuses a new client when it connects rather than misrouting its frames. Move the relay first, then
  the clients.

## Every Rust collection names its storage, and a deployment chooses it (ADR 0086 §16.3)

Landing: the commits that add this section. The committed trees `mesh-rust` and `specs` and the forge goldens are
generated again; the Rust machines of `rust-static-datamodel` are generated twice, once per class.

- **The storage is the last parameter of every collection's type, and none has a default.**
  `BoundedList<T, N>`, `SceString<N>` and `SceBytes<N>` are `BoundedList<T, N, S>`, `SceString<N, S>` and
  `SceBytes<N, S>`, `S` one of the map's markers: `Inline`, the bound reserved in the value, which never allocates
  in any build, or `Heap`, grown as the value fills and never past its bound, which exists under
  `sce-portable-bytes/alloc`. `BoundedMap<K, V, N, S>` and `BoundedSet<K, N, S>` lose their default, and
  `DefaultMapStorage` is gone. The storage no longer follows the crate's `alloc` feature, which Cargo turned on for
  every crate of a build once one asked for it.
- **The families are folded.** `HeapList`, `InlineList` and `SceOwnedList` are `BoundedList`; `HeapBytes` and
  `InlineBytes` are `SceBytes`; `HeapStr` and `InlineStr` are `SceString`. A heap list's `N` is a bound, no longer
  advisory: its push past `N` answers `CapacityExceeded`. A codec's storage profile holds a field `Inline` in
  `SceString<N, sce_forge_runtime::portable::Inline>` and `SceBytes<N, sce_forge_runtime::portable::Inline>`
  (`sce_forge_runtime::portable` re-exports the crate whole, beside the codec's own `codec::Inline` and
  `codec::Heap` profiles); `GrowStr` and `GrowBytes` are the text and byte string of the bound `usize::MAX` on the
  heap.
- **A generated Rust machine declares its storage once.** Every machine file declares
  `pub type <Machine>Storage = ::sce_rust_runtime::portable::Inline;`, or `Heap`, and a private
  `type SceStorage = <Machine>Storage;` that every collection type it holds names, its payload structs and records
  among them; the public name is the machine's, so the machines of one package, which its index re-exports whole,
  do not clash. It is `Heap` for a machine a deployment places on a platform of `class: ap`, and `Inline` for one
  of `class: mcu` and for one generated with no deployment. `sce-codegen generate --platform-class ap|mcu` states
  the class where no `--deploy` is given; the two are not given together. A build script, which no deployment
  speaks for, names its host's class with `sce_build::compile_scxml_for_class(files, PlatformClass::Ap)`;
  `compile_scxml` keeps generating `Inline`. A host builds a value the machine takes in
  `machine::<Machine>Storage`.
- **A schema unit's record that holds a text, a byte string or a list is generic over the storage of what it
  holds**: `pub struct <Schema>Payload<SceStorage: ListStorage>`, and so is a union whose case holds one. A record
  of numbers, truth values and enums alone is unchanged. Another unit names a generic one with the turbofish,
  `schema::SchemaPayload::<SceStorage>`, which a type, a struct literal and a pattern all read. A value moves to
  the other storage at the same bounds with `into_storage::<R>()`, which cannot fail; a collection converts with
  `From` (`BoundedList<T, N, Inline>` into `BoundedList<T, N, Heap>` and back, the same for `SceString`), and
  `map_each` converts each element of a list of records.
- **A generated algorithm is generic over the storage of the collections its signature names**: a list or byte
  string destination is `&mut BoundedList<T, N, SceStorage>` or `&mut SceBytes<N, SceStorage>`, with
  `SceStorage: ListStorage` among its generics, and a record or a map's text it takes is named in the same
  storage. A caller's argument chooses it, as a map's storage was chosen. An algorithm that names a collection only
  in its body holds it `Inline`. A CBOR codec holds its owned texts, byte strings and lists `Inline`.
- **What stops compiling, and how to write it now.**
  - A type written without its storage: name it, `SceString<16, Inline>`, or the machine's
    `machine::<Machine>Storage`.
  - A turbofish that named the bound alone: `SceString::<16>::from_text(..)` is
    `SceString::<16, Inline>::from_text(..)`; a value built where its place's type is written infers the storage
    as before.
  - The runtime's readers take the storage after the bound: `PayloadValue::text::<N, S>()`, `bytes::<N, S>()`,
    `list::<T, N, S>(..)`, `list_within::<T, N, S>(..)`, `saved_state::bounded_within::<T, N, S>(..)`,
    `request_bytes_field::<CAP, S>(..)`.
  - The literal macros take the storage: `sce_text!(16, Inline, "idle")`, `sce_bytes!(4, Inline, b"ab")`.
  - A destination for a generated algorithm that returns a list: `<Inline as ListStorage>::empty_list()`, or a
    list of a written type, `BoundedList::<u16, 4, Inline>::new()`; one of the old `SceOwnedList::new()` leaves the
    storage unknown.
  - `try_from_vec` and `into_vec` are `Heap`'s alone; `try_from_iter` builds a list of any storage from a `Vec`.
  - A `use .. as Alias` of a record that became generic names it with its storage where it is a type:
    `type Card = card::CardPayload<Inline>;`.

## A Rust chain hook is shown each entry as the walk decoded it, at a site its chain's rule holds (ADR 0171)

Landing: the commits that add this section (decisions 4 and 5 of ADR 0171). The Rust codec goldens and every tree of
generated Rust codecs with views change; a consumer regenerates its Rust codecs. No frame decodes differently, and a
read with `()` reads what it read.

- **`codec::ChainHook` is a trait of the entry type and the frame's lifetime**: `ChainHook<'f, E: ?Sized>`, with
  `fn entry(&mut self, site: ChainSite, entry: &E, bytes: &'f [u8]) -> Result<(), EntryRefused>`. `entry` is the
  entry as the walk decoded it (the entry codec's view) and `bytes` what it occupies in the frame; both borrow the
  frame for `'f`, so a hook may keep either past the call. A hook written against the old trait fails with `E0107`
  (missing generics for trait `ChainHook`): write `impl<'f> ChainHook<'f, {Entry}View<'f>> for MyHook`, one impl for
  each entry type the reads it is handed reach (the view of an entry that borrows nothing is named without `<'f>`),
  and judge an entry by the fields of `entry` where it decoded `bytes` again. A hook that judges the bytes alone
  may be one impl for every entry type, `impl<'f, E: ?Sized> ChainHook<'f, E> for MyHook`. `()` admits every entry
  of every type.
- **A view's read with a hook asks for the codec's hook trait**: every codec module generated with views declares
  `pub trait {Codec}Hook<'f>`, whose supertraits are a `ChainHook<'f, E>` of the entry `E` of each chain of the
  codec, as its walk decodes it, and the hook trait of each codec its read hands the hook to (an embedded body, an
  arm, the entry of a list or of a chain), each once; it is implemented for every type that is all of them. A codec
  that reaches no chain asks for nothing. `read_with`, `read_with_inline` and `decode_with` take
  `H: {Codec}Hook<'a>` at the view's lifetime, and a view that borrows nothing takes a lifetime of its own,
  `<'f, H: {Codec}Hook<'f>>`. A hook handed to a read that reaches an entry type it has no impl for fails with
  `E0277` naming that `ChainHook<'f, E>`: add the impl. A consumer names the trait in a generic function of its own
  (`fn read_frame<'f, H: {Codec}Hook<'f>>(..)`) and never implements it. An arm under a build feature (ADR 0072)
  is asked for through `{Codec}GatedHook{i}<'f>`, which asks for nothing in a build without the feature, so a hook
  implements no `ChainHook` for an arm its build leaves out.
- **The site is a constant of the chain's rule**: `ChainScanRule<E>` holds `const SITE: ChainSite`, which each
  generated `{Codec}{Field}Chain` sets to the codec's document name and the chain field's id, and `walk_chain`
  shows every entry at `C::SITE`; `ChainScan` holds `args` alone. In each instance of the scan the site is a
  constant, so a hook that tells its chains apart by comparing `site` with a `ChainSite` constant of its own has
  the comparison folded. A rule or a scan written by hand fails with `E0046` (missing `SITE`) or `E0560` (no field
  `site` in `ChainScan`): move the site into the rule.
- **`ListWalk` and `RecordRead` read with no hook, and a read with one is a trait of its own**: `ListWalk::read(reader,
  args)` is the required method, every chain entry admitted, and `ListWalkWith<'f, H, K>: ListWalk<K>` reads with a
  hook, `read_with(reader, args, hook)`; `RecordRead::read(reader)` likewise, beside
  `RecordReadWith<'f, H>: RecordRead`, and `Record::read_with(hook)` asks `W: RecordReadWith<'f, H>`. The generated
  walks and record kinds implement both, the hooked one for every hook that is the entry's or the arm's hook trait.
  A walk written by hand fails with `E0407` (no method `read_with` in `ListWalk`): rename it `read`, hand the
  entry's own read `&mut ()`, and implement `ListWalkWith` for the hooks it hands on. `show_entry(reader, hook,
  site, &entry, at)` takes the decoded entry.

## A codec with a variant presents the fields beside its arm apart, and each arm has an entry (ADR 0171, decisions 1 and 2)

Landing: the commits that add this section. The Rust golden of every codec with a variant changes: it shows the
envelope's trait and parts and the arms' entries. The bytes `write_source` and `encode_source` write do not change.
A consumer regenerates its Rust codecs.

- **`{Codec}Source` of a codec with a variant keeps `body()` alone.** Every other accessor moves, with its name,
  type and documentation, to `{Codec}EnvelopeSource`, which `{Codec}Source` now requires
  (`pub trait {Codec}Source: {Codec}EnvelopeSource`). A codec with no variant is unchanged.
- **A consumer's own `impl {Codec}Source for T` splits in two.** It fails with `E0407` (the accessor is not a
  member of `{Codec}Source`) and `E0277` (`T: {Codec}EnvelopeSource` is not satisfied): move every accessor other
  than `body`, unchanged, into `impl {Codec}EnvelopeSource for T`, and keep `body` in `impl {Codec}Source for T`.
  Nothing else in the impl changes.
- **A call of an accessor by its trait's path names the envelope's trait**: `{Codec}Source::header(&v)` is
  `{Codec}EnvelopeSource::header(&v)`. A method call `v.header()` on a value bounded by `{Codec}Source` compiles as
  it did; on a value of a concrete type, bring `{Codec}EnvelopeSource` into scope where `{Codec}Source` was.
- **`{Codec}EnvelopeParts`** holds the fields of `{Codec}Parts` other than `body`, in the same types, and implements
  `{Codec}EnvelopeSource`: a ready-made envelope a caller fills from what it already has. It carries `<'a>` where a
  field beside the arm borrows (text, bytes, a list or an embedded body), and none otherwise.
- **Each arm has an entry on `{Codec}Wire`**, named by the arm's import alias, and the default arm's by `default`:
  - `encode_{arm}(src, body, w)` writes a value whose fields beside the arm `src` presents (any
    `{Codec}EnvelopeSource`) and whose arm is that one, with `body` any source of the arm's codec. It writes the bytes
    `encode_source` writes for the value that holds that arm, and answers what it answers.
  - `encode_default(src, tag, body, w)` takes the tag the default arm holds, a `{Codec}UnknownTag`.
  - `count_{arm}` counts what the entry writes, with nothing written; `write_{arm}` is the entry without the guard
    a parent has made, as `write_source` is, and `write_{arm}_in` takes the flags a parent sets, where
    `write_source_in` exists.
  - Each takes the flag inputs `encode_source` takes, and an arm under a build feature has its entries under the
    same `#[cfg]`.
- **A sender that knows its arm calls the arm's entry.** The entry reaches that arm's codec and no other, so an image
  that calls the entries of the arms it sends holds the writers of those arms alone; it is generic, so an entry no one
  calls is not compiled. Where the writes before the body are a function of their own (`write_envelope`,
  ADR 0126), every entry calls that one function. A value that holds its arm as a run-time choice is written by
  `encode_source`, as before.

  ```rust
  let envelope = CodecZenohRequestEnvelopeParts {
      header: 0x1c,
      rid: 7,
      keyexpr: &key,
      extensions: None,
  };
  CodecZenohRequestWire::encode_codec_zenoh_msg_put(&envelope, &put, &mut sink)?;
  ```

## A source presents a bytes field as a run of slices (ADR 0171, decision 7)

Landing: the commits that add this section. The Rust golden of every codec with a `bytes` field changes: the type of
its source's accessor, and the encode's write of the field (`_v.write_to(w)?` where it was
`w.write_bytes(_v.into_inner())?`). The bytes every encode writes do not change. A consumer regenerates its Rust
codecs.

- **The accessor of a `bytes` field returns `Bounded<impl ByteRun, MAX, MIN>`** in place of `Bytes<'_, MAX, MIN>`,
  in an `Option` where a gate leaves the field out, and as the member of the group where a gate decides it with
  others. `sce_forge_runtime::codec::ByteRun` is the bytes of one field as a run of slices: its length is its
  `Entries::entry_count`, the bytes of every slice together, `slices()` yields the slices in order, and it is
  `Copy`. The encode writes a length or a count from `len()` and the bytes by one write for each slice.
- **A source of the consumer's own may keep returning `Bytes`**: `&[u8]` is a `ByteRun`, so a `Bytes` is a run of
  one slice. The signature is the trait's; the body is unchanged. A concrete return type in its place refines the
  trait's signature, which rustc warns of (`refining_impl_trait`) and a build that denies warnings refuses.

  ```rust
  fn parameters(&self) -> Option<Bounded<impl ByteRun, { usize::MAX }>> {
      self.parameters // an Option<Bytes<'_, { usize::MAX }>>, as before
  }
  ```

- **A source may present a field that lies in several places as a gathered run**, with nothing copied together:
  `Gathered::new(&[first, second])` holds the slices in order, and `Bounded::new` holds it to the field's bound by
  its bytes, not by its slices: `None` for a run of more than `MAX` bytes or fewer than `MIN`. A bare
  `&[&[u8]]` is a list, which a `Bounded` counts by the slice, so it is no `ByteRun`.

  ```rust
  fn parameters(&self) -> Option<Bounded<impl ByteRun, { usize::MAX }>> {
      Bounded::new(Gathered::new(&self.parameter_pieces))
  }
  ```

  A run type of the consumer's own implements `Entries`, its count the bytes of its slices together, and
  `ByteRun`, and is `Copy`.
- **A codec whose source is read into its parts presents the one slice they hold**: where a codec's parts are made
  from any source of it (`{Codec}Parts::of`) or its write lowers its source to its parts (`write_parts_in`), the
  accessor of a `bytes` field returns `Bytes<'_, MAX, MIN>` as before, since its parts hold the field as one slice.
- **Two runs are compared by their bytes**: `a.same_bytes(&b)` on two `Bounded` runs, or `ByteRun::same_bytes` on
  two runs, holds when they hold the same bytes, however each is cut; two `Gathered` are equal on the same terms. Two
  values of the accessor are opaque types and have no `==`.
- **The table writer of a cold codec (ADR 0155) writes a row's bytes as a run**: `TableSource::bytes(row) -> &[u8]` is
  gone, and a row's bytes are `byte_count(row)` and `write_bytes(row, sink)`. A `TableSource` written by hand fails
  with `E0407` (no method `bytes` in `TableSource`): count the row's bytes in `byte_count`, and write them, slice by
  slice, in `write_bytes`.

## A variant's tag may leave flags out, and a dispatch holds at every use of its import (ADR 0100 §1.1, §1.2)

Landing: the commits that add this section. No document that uses neither construct changes: its model, its
`--emit-ast`, its generated code and its bytes are as they were.

- **`codec/variant-arm-body-caller-tag-unsupported` is retired.** An `<sce:arm>` or an `<sce:default>` whose body is a
  variant whose tag its caller supplies is accepted: with a `<sce:variant-dispatch>` on the import, the caller hands
  the body the bits of the flag it names; with none, the body's `default="true"` arm, and a body with neither is
  `codec/variant-dispatch-arms-not-distinguishable-without-default`, as at an embed. A consumer that matched the
  retired code in a `--error-format=json` record matches those codes instead. Rust, C++, C11, Go, Kotlin and Python
  print such an arm; Swift refuses it with `generate/unsupported-feature`, naming the arm.
- **`tag-except` on `<sce:variant>`** (`tag="header" tag-except="header.Z"`) dispatches on the whole field with the
  named flags cleared. The forge AST carries it as `tag_except`, a list of flag names, on the variant, absent when
  the attribute is. A covered flag (inside the tag) is the arm's and no value presents it; an excepted flag keeps
  its role. Rust, C++, C11, Go, Kotlin and Python print the construct; Swift refuses it with
  `generate/unsupported-feature`. A default arm whose body reads bits of the tag is a pair of its tag and its body,
  made by one checked constructor in each language (SCE_FORGE.md §4.6, docs/adr/0100 §1.2).
- **Two new codes**: `codec/variant-dispatch-arm-tag-unmatched` (a dispatch inside the tag whose bits name no arm
  of the body) and `codec/constraint-on-derived-element` (a chain that ends on a flag its entry's tag covers). Both
  are `validation` and carry no fix.

## A Rust view scans a chain by one routine over its rule as data (ADR 0173, decision 4)

Landing: the commits that add this section. The Rust golden of every codec generated with views changes; the bytes
a decode reads, the frames it refuses and what a hook is shown do not.

- **A chain whose rule is a bit range of its entry's carrier is scanned by `codec::walk_chain_with`**, generic over
  the walk and the hook alone, handed `&{CODEC}_{FIELD}_SCAN`, a `static codec::ChainScanTable` the codec's module
  holds: the site (`ChainSite`, compared by value as before), the chain's `ChainTable` (its end, its depth, the
  bits of the entry's carrier that end it, what it carries) and the carrier's place among the entry's fields. Every
  chain of one entry read with one hook is one instance of the routine. Such a chain's
  `impl ChainScanRule<..> for {Codec}{Field}Chain` is no longer printed; its `ChainEnds` and `ChainRule`, which the
  eager read is instantiated at, are.
- **Every view implements `codec::EntryCarriers`**: `fn carrier(&self, field: u8) -> u64` answers the number each
  unsigned `<sce:flags>` carrier no gate reads holds, by its place among the codec's fields.
- **A chain that keeps its rule as a type says why**: a chain that carries a test of the entry before it
  (`<sce:entry-flag-bind>`), or whose end flag is of no carrier its entry answers, is scanned by `walk_chain` as
  before, and its `ChainScanRule` impl is printed under a comment that names the reason.
- `ChainHook` and `{Codec}Hook` are unchanged: a hook written for the typed scan compiles and is shown the same
  entries at the same sites.

## A chain states which entries it admits, and a participant's read judges them (ADR 0173, decision 5)

Landing: the commits that add this section. A document that does not use the construct changes no further than
decision 4 changes it: its model, its `--emit-ast` and its bytes are as they were.

- **`<sce:tlv-chain unknown-mandatory="refuse" mandatory-flag="<carrier>.<flag>">`** with one
  `<sce:known id="..." repeat="last|refuse"/>` per identity the chain knows (SCE_FORGE.md §4.6.5). The forge AST
  carries it as `admission` on the chain (`mandatory_carrier`, `mandatory_flag`, `known`: `id` and `repeat`), absent
  when the attribute is.
- **`codec::ChainHook` gains `const ADMITS: bool = true`.** A hook written before is a participant's: a view's read
  with it, or with no hook, refuses a frame whose chain holds an unknown entry marked mandatory or a refused repeat
  (`CodecError::ChainEntryRefused`), and skips an unknown entry not marked mandatory without showing it. A hook
  that reads for an observer (an analyzer) sets `const ADMITS: bool = false;` in its impl and is shown every entry.
  The eager decode reads every entry, as before. Only a chain whose document states admission is judged.
- **The runtime gains `codec::ChainAdmit`, `codec::Repeat` and `ChainScanTable::admitting`**, which the generated
  scan table of such a chain holds.
- **Every backend but Rust refuses the construct by name**, and every document that imports a codec that states
  it (`generate/unsupported-feature`). The library function that answers the sentence the conformance schedule
  reads is `codec_construct_refusal_file` (it was `codec_identity_dispatch_refusal_file`): it answers a construct
  of identity dispatch (ADR 0100) and a chain's admission alike.
- **Four new codes**, each `validation` with no fix: `codec/chain-admission-incomplete`,
  `codec/chain-known-id-duplicate`, `codec/chain-mandatory-flag-not-carrier-bit` and
  `codec/chain-known-id-outside-identity`.

## An importable unit carries its document's digest, and an importer may name it by its path (ADR 0174)

Landing: ADR 0174 steps 2 to 4 (2026-11-30). Every generated enum, event schema and algorithm changes, so a
consumer regenerates; what a unit holds and does does not change.

- **Every unit of an importable document defines its document's digest**: `pub const SCE_DOCUMENT_DIGEST: u64` in
  Rust, `const SceDocumentDigest uint64` in Go, `const val SCE_DOCUMENT_DIGEST: ULong` in Kotlin, a module-level
  `SCE_DOCUMENT_DIGEST` in Python, a `static let sceDocumentDigest` on the unit's type in Swift, and
  `#define SCE_DOCUMENT_DIGEST_<NAME>` in C11 and C++.
- **Two units in one namespace define it twice.** The generator gives each unit its own Rust module, Go package and
  Kotlin package, and these do not collide. A consumer that puts two units in one Rust module (two `include!`s in one
  `mod`, error E0428), one Go package or one Kotlin package gets a duplicate definition; it gives each unit a module
  or package of its own. C11, C++, Python and Swift name the constant by its unit or file and are not affected.
- **A Rust, C11 or C++ build may name where an imported document's unit already lives** instead of taking the copy
  the generator writes beside the importer: `sce-codegen generate --extern <document>=<path>` (repeatable; also
  `check`, a tree's `[extern]` table and `ForgeCompileOptions::externs`). In Rust the path is the module that holds
  the unit (`what_am_i=::codecs::what_am_i`); in C11 and C++ it is the header to include. The importer then asserts
  at compile time that the unit at the path carries the digest of the document it was generated against, so a unit
  generated from another revision does not compile. Go, Kotlin, Python and Swift refused `--extern` by name until
  ADR 0174 step 5 (the next section); a statechart's imports still do.

## Go, Python, Kotlin and Swift name an imported unit by its path too (ADR 0174 step 5)

Landing: ADR 0174 step 5 (2026-12-02). Every generated Kotlin and Swift enum, event schema and algorithm changes, so
a consumer regenerates; what a unit holds and does does not change.

- **A Kotlin unit of an importable document also declares its digest by a name that carries it**,
  `const val SCE_DOCUMENT_DIGEST_<digits>: ULong`, and a Swift unit a top-level
  `public enum SceDocumentDigest_<Document>_<digits> {}`: the name an importer in another package or module imports.
  Neither language compares two constants as it compiles, so a unit of another revision of the document, which
  declares another name, leaves that import unresolved. Two Kotlin units in one package already collide on
  `SCE_DOCUMENT_DIGEST` (the section above); the Swift name carries the document's, so the units of one module do not.
- **`--extern` is taken by every lane.** Go: the package's import path (`what_am_i=example.com/generated/kinds`),
  imported under the document's name where its last element is another. Python: the module, absolute or relative
  (`what_am_i=kinds.what_am_i`). Kotlin: the package the document's unit is generated in, which is fixed by the
  document (`what_am_i=com.sce.generated.what_am_i`); any other package is refused. Swift: the module the unit is
  compiled into (`what_am_i=Kinds`), imported whole beside the import of the digest's enum.
- **How the importer is held to the document**: a Go importer writes, after its import block, a blank function whose
  array index is out of range unless the digests agree, so `go build` stops on it; a Python importer raises
  `ImportError` naming both digests as it is imported; a Kotlin or Swift importer does not compile.
- **A Go, Kotlin, Python or Swift run given `--extern` was refused with `generate/unsupported-feature`**; it is now
  taken, and a path the lane cannot spell is `generate/extern-path-malformed`. A statechart's imports still refuse
  the mapping with `generate/unsupported-feature`.

## A Rust machine is built where it lives: its policy, a restore and a child (ADR 0175)

Landing: the commits that add this section. Every generated Rust machine changes, so a consumer regenerates; what
a machine does, saves and restores does not change.

- **Every generated policy has an `_in_place` form of each constructor**: `new_in_place(slot, ..)`,
  `new_with_session_id_in_place(slot, id, ..)`, `new_with_checked_session_id_in_place(slot, id, ..)` and their
  `_simulated` twins, each writing the policy into `slot: &mut MaybeUninit<Policy>` and returning it. The by-value
  constructors are unchanged. A host that keeps a machine in a box builds it there with
  `Engine::new_boxed_with(|slot| Policy::new_with_session_id_in_place(slot, id))`, or in a slot of its own with
  `Engine::new_in_place_with`; `Engine::new` and `Engine::new_in_place` are unchanged.
- **A generated machine now holds `unsafe`**: its policy is written one field at a time through each field's address.
  A crate that includes a generated machine and writes `#![forbid(unsafe_code)]` does not compile; it writes
  `#![deny(unsafe_code)]` and allows `unsafe_code` on the module that holds the machine.
- **`<Machine>Persist` gains `restore_in_place` and `restore_boxed`**, which take an initializer that writes the
  policy (`|slot| Ok(Policy::new_in_place(slot))`) in place of the policy; `restore_with` and `restore` are
  unchanged. **`PersistentPolicy`** requires `restore_in_place` and provides `restore_with` and `restore_boxed`
  from it: a policy that implements the trait by hand implements `restore_in_place`, and a generated tree written
  before this landing is regenerated.
- **`sce_rust_mesh::served::SessionHost::policy(key)` is `build_policy(key, slot)`**: the host writes the policy into
  the slot it is handed (`Ok(Policy::new_in_place(slot))`) and returns it, and the session's engine, built and
  restored in its box, is kept there.
- **`sce_rust_scenarios::replay_with_hosts` takes `Box<Engine<P>>`**, and `Hosts::restorer` a closure that returns
  one; `replay` and `replay_with_host` still take the engine by value.

## A Rust view judges a list's law in the scan that counts it (ADR 0065 §6 R8, amended 2026-12-01)

Landing: the commits that add this section. Every generated Rust view that scans a chain changes, so a consumer
regenerates; what a view reads, refuses and holds does not change.

- **`walk_chain` and `walk_chain_with` take a judge after the scan**: `walk_chain::<W, C, H, J, K>(reader, hook,
  scan, judge)` and `walk_chain_with::<W, H, J, K>(reader, rule, hook, scan, judge)`, each entry the scan counts
  handed to `judge`. Code that calls them by hand passes `&mut ()` for a list with no law and adds `_` for `J` in
  its turbofish. A generated view passes `&mut _law`, a `Judging`, for a list held to a law.
- **`Judging<A, E>` and `Judge<E>` are new** in `sce_forge_runtime::codec`. A view's scan steps the law on each
  entry as it reads it, and `Judging::lawful(list)` makes the `Lawful` list from that judgement, so the list is not
  read again by `Lawful::new`: each entry of a lawful list is decoded once, and the view links no copy of the entry's
  read made for the check alone. `Lawful::new` is unchanged and still makes a list held in memory.
- A frame whose entries break the law is still refused with `PresentIfMismatch`, recorded after the scan as before.

## A Rust view's chain scan links what its chains state (ADR 0173 decision 4 and ADR 0065 §6 R8, amended 2026-12-02)

Landing: the commits that add this section. Every generated Rust view that scans a chain by its table changes, so a
consumer regenerates; what a view reads, refuses, shows a hook and holds does not change.

- **`walk_chain_with` takes the table's admission as a type**: `walk_chain_with::<W, H, J, A, K>(reader, rule, hook,
  scan, judge)`. Code that calls it by hand adds `_` for `A` in its turbofish.
- **`ChainScanTable<A = AdmitsEvery>`**: `ChainScanTable::new` makes a `ChainScanTable`, which admits every entry,
  and `.admitting(&ADMIT)` a `ChainScanTable<&'static ChainAdmit>`, the type the generated `static` of a chain that
  states its admission names. `codec::Admits` (sealed) and `codec::AdmitsEvery` are new. A program links the
  judgement of an admission only where one of its chains states one.
- **A scan table states no carry**: `ChainScanTable::new` refuses a `ChainTable` that carries, at compile time, and
  the scan hands each entry what the walk's `advance` carries, as `walk_chain` does. A table the generator wrote
  never carried. `ChainAdmit::new` refuses an identity outside the bits its `id` reads, at compile time.
- **`Judging::step` is one function out of line for each law**, which every scan of the list calls; the scans count
  and judge an entry in one test of the frame.

## A printed Go codec reads a flag input its group says, and hands a printed codec none it says (ADR 0081 step 4)

Landing: the commits that add this section; the Go goldens are regenerated after them. They move the positional
codecs whose value says a flag input by the group the input decides (`codec_zenoh_value_zbuf`,
`codec_chain_flag_entry`), and those whose value says one through a codec it holds that no gate of theirs reads
(`codec_zenoh_value_entry`); a template codec that holds such a codec (`codec_zenoh_query_value`, the
`codec_chain_flag_*` and `codec_repeat_flag_*` parents) changes its encode. A codec whose input the one field
gated on it alone says was unchanged by them; the next section prints it.

- The fields such an input decides are one group of the value, as a group of the codec's own flag is:
  `zbuf.ValueLen`, `zbuf.Encoding` and `zbuf.Slices` are read through `zbuf.AfterShm()`, a
  `pkg.ZbufAfterShm` whose arms `pkg.ZbufAfterShmAfterShm` and `pkg.ZbufAfterShmNotAfterShm` present their
  members by method; make the value by `pkg.MakeZbuf(pkg.MakeZbufAfterShmNotAfterShm(value))`.
- `Encode`, `EncodeToBytes` and `EncodeSource` take no argument for an input the value says:
  `zbuf.Encode(w, afterShm)` is `zbuf.Encode(w)`. The encode writes the input as the arm the value holds says it;
  the decode still takes it, `pkg.DecodeZbuf(cursor, afterShm)`.
- A parent hands such a codec's encode nothing for the input, a template's chain included: code that wrote
  `entry.Encode(w, afterShm)` writes `entry.Encode(w)`.

## A printed Go codec reads a flag input the field gated on it alone says, and a log over it stores it (ADR 0081 step 4)

Landing: the commit that adds this section; the Go goldens and every Go conformance tree are regenerated after it.
The printed set grows by the positional codecs whose value says a flag input by the field gated on it alone and
whose every other form the printer lowers (`broadcast_log_conformance_flagged_event` among them), and a template
codec that holds one changes its encode.

- `Encode`, `EncodeToBytes` and `EncodeSource` take no argument for such an input: `token.Encode(w, z)` is
  `token.Encode(w)`. The decode still takes it, `pkg.DecodeToken(cursor, z)`.
- The codec's package declares `{Codec}Input{Name}(src {Codec}Source) byte` for each input its value says by a field
  or a group of its own: 1 where the field is there (where it is absent, for a field gated on the input's clear
  state), or where the arm of the group the source presents sets it.
- A broadcast log over such an element reads the flag off the element through that function on `Publish`, so no
  entry is stored under a flag its bytes disagree with: `Publish(publisher, &element)` where it was
  `Publish(publisher, &element, flags)`. A log whose element also takes a flag its value does not say takes those as
  `{Log}GivenFlags` (`Publish(publisher, &element, given)`). The item a read returns still holds every flag in
  `{Log}Flags`. A log over a printed element that says a flag only through a codec it holds, or in some of its
  values only, is refused by name at its `<sce:element-type>` row.

## A journal entry's origin id has a bound of its own (ADR 0114 D6, amended 2026-12-02)

Landing: the commits that add this section. No committed generated tree reads a page of the journal, so none is
regenerated; a consumer regenerates the Rust machines that do, whose lift passes one argument more.

- The derived entry of a read of the journal bounds `origin` by `journal_origin` (256 bytes, which `--limit` moves),
  no longer by `journal_page_bytes`.
- `sce_rust_runtime::journal::page_description`, `write_page` and `open_page` take the bound of an origin id after
  the page's bytes: `write_page(&entries, 64, 65536, 256)`.
- `sce_rust_host_features::NamedBounds` has `journal_origin` (a literal that names every field adds it, or ends in
  `..NamedBounds::LIBRARY`).
- `sce_rust_session_store::JournalStore::observe` refuses an origin id past `ORIGIN_BYTES` (256) as
  `OriginPastBound`; a store written elsewhere judges it with `OriginPastBound::judge` and runs
  `journal_conformance::an_origin_id_is_held_to_its_bound`.

## A C or C++ host length is held to its bound by the runtime (ADR 0077 §2, amended 2026-12-02)

Landing: the commit that adds this section. It changes the decode of every codec that holds the bytes it has left
(a `tail`) or the entries of a list read to the end of the frame to a bound, in C and in C++; a length read in its
own unsigned type is compared as before.

- `sce_forge_length_within_bound` in `sce/forge/codec.h` (C) takes its bound as a `uint64_t`:
  `bool sce_forge_length_within_bound(size_t len, uint64_t bound)`. A call written with a `size_t` bound compiles
  unchanged; a bound past the target's `SIZE_MAX` now keeps its value where it was wrapped to a smaller one before.
- The C++ runtime gains `SCE::Forge::length_within_bound(std::size_t len, std::uint64_t bound)` in
  `sce/forge/codec.h`, which the generated decode calls. Nothing a consumer wrote calls it.
- A decode refuses the same frames as before. The generated code no longer writes `_n > 4294967295ULL`, which was
  always false where `size_t` is 32 bits and an error under `-Werror=type-limits`; a build that turned that warning
  off for SCE's headers may turn it back on.

## A Rust cold codec is a table of its value's layout (ADR 0180, step 3)

Landing: the commits that add this section; the Rust goldens and generated trees are regenerated after them. Every
positional Rust codec changes the type of its value, so a consumer regenerates. A build that gives no
`--inline-decode-for` reads and writes every codec as before, by its printed body; a build that gives one reads and
writes each codec outside the hot closure through the runtime's one interpreter over the table of its value's layout.
What a codec reads, refuses and writes does not change in either.

- **The generator prints no ADR 0155 field table**: the cold codecs' generated tables and their `TableOut` and
  `TableSource` impls are gone, with the census of a set's shared tables; a codec off the hot path is printed until
  a table of ADR 0180 reads its forms. A consumer that called a cold codec's table by hand calls the codec's own
  methods, which every build keeps.
- **A positional codec's value and its owned form are `#[repr(C)]`**, and a gated field is a
  `sce_forge_runtime::table::Maybe<T>` in place of an `Option<T>`: `Maybe::some(v)`, `Maybe::none()`,
  `is_some`, `as_option`, `as_option_mut`, `into_option`, `set` and `take` read and write it as an
  `Option`, and `Debug` shows it as one. A view, the parts a sender fills and a gate group's members keep
  `Option`. Code that wrote `value.id = Some(7)` writes `value.id = Maybe::some(7)` or `value.id.set(7)`; code
  that matched `value.id` matches `value.id.as_option()`.
- **The lent profile holds a byte string and a text as the frame's runs**: `Lent<'f, D>` answers
  `table::FrameBytes<'f>` and `table::FrameText<'f>`, which deref to `[u8]` and `str`, in place of a slice and a
  `&str`; a lent value made by hand takes them by `FrameBytes::new(bytes)` and `FrameText::new(text)`.
- **The inline profile holds a list in `sce_portable_bytes::BoundedList<T, N, Inline>`**, the type the borrowed
  value already spells, so an owned value and its borrowed form hold one list type. It reads as the
  `heapless::Vec` it replaces: `capacity()` is `N` (in `Heap` storage, the slots allocated so far, never past `N`).
- **`--printed <codec,..>` (Rust, with `--inline-decode-for`) names the codecs a build keeps printed off its hot
  path**, checked against the set as the hot roots are. `--inline-decode-for=` with no codec names an empty hot set:
  every codec is then a table where its forms allow.
- **Every codec that takes a profile declares `{Codec}Stated`**, what a table of its value, or of a codec it holds,
  asks of a profile beside `{Codec}Storage`: `table::StatedProfile`, `StatesBytes`, `StatesStr` or `StatesList`
  for each variable field's tag, and each held codec's `{Codec}Stated`. It is declared in every build, and
  `{Codec}Storage`, `{Codec}LentStorage` and `{Codec}From<'f>` do not name it, so no public type depends on the
  build's lists.
- **A codec's `encode` and `encode_to_vec` ask `where S: {Codec}Write`**, a trait declared beside `{Codec}From<'f>`,
  and its decode and read functions ask `where S: {Codec}From<'f>` as before; the signatures are the same in every
  build. Each trait carries a hidden method that reads or writes the value in the form its build gives it, and its
  blanket impl is where the form shows: where the build reads and writes the value by its table, the impl of
  `{Codec}From<'f>` asks `{Codec}Stated + table::LendsFor<'f>` and that of `{Codec}Write` asks `{Codec}Stated`;
  elsewhere they ask what `{Codec}Storage` and `{Codec}From<'f>` ask. A codec that holds a table codec asks it
  through its own `{Codec}From<'f>`, which names the held codec's. Code generic over `S: {Codec}Storage` that calls
  `encode` adds `S: {Codec}Write`, which every profile has where the codec is printed. The runtime's `Heap`,
  `Inline` and `Lent` state themselves, and a deployment generated with the tree's lists states its own. A profile
  written by hand that holds a table codec implements `StatedProfile` and `LendsFor`, both `unsafe` to implement,
  under the safety conditions their docs give, and answers with containers whose layout is stated; one that answers
  with a container of its own (ADR 0077 section 7) holds every codec its build keeps printed, so its build names the
  codecs it holds in `--printed`.
- **A table is two traits**: `table::TableType`, which has no lifetime and through which a value is written and
  counted (`table::write`, `table::measure`), and `table::TableLayout<'f>`, through which a frame of `'f` is
  read. Both are sealed: only generated code implements them. A consumer calls the codec's own methods, which are
  one call of an entry point each.
- **A codec no table states stays printed and its unit says why** in a comment above its impls, in every build, `is
  not a table of its value's layout`, followed by the reason: an encoding that is not positional, flag inputs its
  caller hands it, a gate that decides a group, a chain, a variant, a field of bits within a byte, or a list held to a
  law. The reason is the codec's own: a codec it holds counts as one a table states, and says in its own unit where
  it is not. A codec a build keeps printed by its lists, or that holds a printed one, has no such comment.
- **`sce-codegen deployment` takes `--inline-decode-for` and `--printed`** with the `generate` that wrote the tree
  it serves, and checks them against the same set. Given them, the deployment's file holds the `unsafe impl`s of
  `StatedProfile` and `LendsFor` and of `StatesList` for each list it caps; given neither, it is as before.
- **A tree generated with `--inline-decode-for` holds `unsafe`**: each table's impl is an `unsafe impl`. A crate
  that includes such a tree and writes `#![forbid(unsafe_code)]` does not compile; it writes
  `#![deny(unsafe_code)]` and allows `unsafe_code` on the module that holds the tree.

## A codec's list is the language's list in every profile; `heapless::Vec` is no longer one

Landing: the commits that add this section. No generated tree changes and nothing is regenerated: every tree
already names `BoundedList` (ADR 0180, step 3). What changes is a profile a consumer wrote by hand.

- **`heapless::Vec<T, N>` is no longer a list a profile can hold a codec's list in.** The runtime no longer gives it
  `SceList`, `HeldList`, `Entries`, `Fewest` or `FromEntries`, so a deployment's `HoldsList` impl that
  answers `type List<T> = sce_forge_runtime::heapless::Vec<T, N>` stops compiling. Answer
  `sce_forge_runtime::codec::BoundedList<T, N, sce_forge_runtime::portable::Inline>` (or `portable::Heap`), which
  holds the same entries at the same capacity and refuses past it alike.
- **Why**: a decoded value's owned projection takes each list by value and stops at the first entry whose projection
  fails, dropping the rest of the list's walk. `heapless::Vec`'s walk by value indexes its slots in its drop, so
  every `try_into_owned_in` of a codec with a list held a bounds check and the panic it calls. The language's list
  reads each slot by its position past the slots' address, and its walk and drop hold no bounds check.
- **`Bounded` and `BoundedIter` convert from the language's list where they converted from `heapless::Vec`**:
  `Bounded::<BoundedList<T, N, S>, MAX>::from(list)` and `BoundedIter::from(&list)`, `N <= MAX` checked when
  the call compiles, as before.
- `sce_forge_runtime::heapless` is still re-exported, for a generated bounded collection's backing and a content
  line's text.

## A Rust view of its own is a table of its layout too (ADR 0180, step 4)

Landing: the commits that add this section; the Rust goldens and generated trees are regenerated after them. Every
Rust codec with a byte string, a text or a view changes a public type, so a consumer regenerates. What a codec reads,
refuses and writes does not change, but for the one refusal the bullet on a view's list names.

- **`Bytes` and `Text` hold the frame's runs in every build**: `Bytes<'a, MAX, MIN>` is
  `Bounded<table::FrameBytes<'a>, MAX, MIN>` and `Text<'a, MAX, MIN>` is `Bounded<table::FrameText<'a>, MAX, MIN>`,
  a pointer and a length `#[repr(C)]` in place of a slice and a `&str`. A value made by hand takes them by
  `Bounded::try_from(slice)` or `Bounded::try_from(text)`, which answers `CodecError::LengthOutOfRange` outside
  the bounds, where it called `Bounded::new(slice)`; code that read one by `into_inner()` reads `.as_slice()` or
  `.as_str()`, and `into_inner()` answers the `FrameBytes` or `FrameText`, which deref to `[u8]` and `str`
  and compare with a slice, an array or a `str` as the slice did, so `*value.as_bytes() == bytes[..]` reads as before.
  `into_lent`, `lent_bytes` and `lent_text` are gone: `as_bytes` and `as_text` answer what the last two did.
- **A view of its own is `#[repr(C)]` and holds a gated field in `Maybe`**, as the value does since step 3: code that
  wrote `view.id.map(..)` writes `view.id.as_option().map(..)`, and `view.id.is_none()`, `is_some` and
  `into_option` read it as before. The parts a sender fills and a gate group's members keep `Option`; the step 3
  section's "a view keeps `Option`" no longer holds.
- **A view's list is a `ListView` laid out `#[repr(C)]`**: the frame's run of its entries, their count and the values
  each entry is handed. Its count is a `u32`, so a frame that says more entries than that, of a list the protocol
  bounds past it or by nothing, is refused with `TooManyElements` before an entry is read, by the printed view and by
  its table alike; a list read to the end of the frame is refused at the entry past it. A frame that said such a
  count was refused before, if at all, for the bytes it lacked (`NeedMoreBytes`).
- **A view is read and written by its table wherever its value is**: a build that gives `--inline-decode-for`
  prints, beside the value's table, the view's, the same rows at the view's places, with `table::TableType` and
  `table::TableLayout<'a>` and `TableForm::View` in its key; the view's `read_with` and `encode` are then one call
  of an entry point each. A view read by its table shows its hook nothing, since a table reaches no chain until step
  5. A view whose list's entry is larger than the walker's place for an entry (256 bytes, aligned to 16) does not
  compile in such a build: the build names the codec in `--printed`.
- **A table states a byte string's or a text's container by `table::StatedString`**, and a list's by
  `table::StatedContainer` as before: `StatesBytes::BYTES` and `StatesStr::STR` are a `table::StringHeld`, which
  has no form for a list a view reads, so no row holds a string as one. `SceString` and `FrameText` no longer
  implement `StatedContainer`; code that named `<SceString<N, S> as StatedContainer>::HELD` names
  `<SceString<N, S> as StatedString>::HELD`. A profile that answers with `SceBytes`, `SceString` or the frame's
  runs is stated as before.

## A Rust codec's chains and variants are rows of its table (ADR 0180, step 5)

Landing: the commits that add this section; the Rust goldens and generated trees are regenerated after them. A build
that gives `--inline-decode-for` now reads and writes by its table a codec with a chain, a variant or a field padded
to its offset, which it kept printed before. What a codec reads, refuses and writes does not change.

- **A variant's enum is `#[repr(C, u8)]` in every build wherever a table can state its codec**, whether or not the
  build reads it by its table, so naming a codec hot changes no layout; each arm's discriminant is written out, the
  default arm last; the owned enum, the borrowed one and the view's alike. Code that matched the enum reads it as
  before; code that cast an arm to an integer reads the discriminant the attribute fixes. An enum can be larger than
  it was where the compiler had folded its tag into a niche of an arm's body, or had placed a default arm's tag in the
  bytes after the discriminant. A codec that stays printed for its shape keeps its enum as before.
  `{Codec}UnknownTag` is `#[repr(transparent)]` over its integer in every build.
- **A body its caller's tag dispatches is read by `table::read_handed` and `table::read_in_place_handed`**, new
  entry points that hand a table the values its caller gives it, here the tag. The codec's read keeps its `tag: u8`
  parameter, so no call a consumer wrote changes.
- **A view read by its table shows each chain entry to its hook**, where it showed nothing in step 4: its read hands
  the table `{Codec}TableHook`, an adapter over the hook, and `{Codec}Hook<'f>` gains two hidden provided methods,
  `table_admits` and `show_table_entry`, by which it answers for each entry type it is a `ChainHook` of. A hook
  implements the `ChainHook`s it did; an `ADMITS` of false is an observer whose entries no admission judges, as
  in the printed read. The trait's methods and `{Codec}TableHook` are declared in every build, the same items
  whichever codecs the build names hot or keeps printed. `table::TableHook` gains the provided method `admits`, true
  where a hook judges, which `table::ChainHookOf` answers by its `ChainHook`'s `ADMITS`.
- **The owned value's read judges no chain entry by what its chain admits**, as its printed eager read judges
  none; the view's read judges each.
- **`view::NonEmptyListView` is `#[repr(C)]` and implements `table::StatedContainer`**, its first entry held in
  place. Its methods are as before.
- **The reasons a unit gives for a codec no table states change**: a chain, a variant and a codec of no field are no
  longer reasons; a codec of no field is a table of no row. A codec stays printed for a variant whose tag is a byte
  its arm's body reads again, a variant of more than 255 arms, an arm a value made by default holds under a build
  feature, a body its caller's tag dispatches that a field or a list holds or that no row hands a tag, an arm whose
  body is handed bits the encode derives from that body's arm, a chain whose rule is read off a field of its entry
  that is no number every entry holds, or an arm whose codec, or the codec that arm holds, states no layout.

## A statechart's call that takes a text or a byte string back from an algorithm is refused by name

Landing: the commits that add this section. No generated tree changes: no committed statechart makes such a call.

- A `sce-static` statechart that calls an imported algorithm returning `string[N]` or `bytes[N]`, or taking a
  `bytes` parameter, is refused by every lane and by the Interpreter where its lowering of the document begins:
  `generate/unsupported-feature`, "`F(…)`: an imported algorithm that returns a text has no rust lowering of the
  call yet" (or `returns a byte string`, or `takes a byte string (its parameter N)`), naming the lane. A call
  beside a record, a list or a value of an enum read "`F(…)`: the text it returns crosses no Rust adapter yet";
  it reads the same words as any other now.
- A call of such an algorithm whose slots are all scalars reached each lane before, and no test ran what it
  generated: a Rust machine handed a `bytes[N]` return no destination and handed its `SceBytes` where the
  algorithm takes `&[u8]`, so it did not compile although `check` passed it. A consumer whose machine made such
  a call on another lane gets the refusal in its place.
- An algorithm that returns a text or a byte string is generated as before, and a host calls it as before. A text
  a statechart hands an algorithm is handed on as before.

## A Rust algorithm writes the text it returns into its caller's storage (ADR 0184, D1)

Landing: the commits that add this section. No committed generated tree changes: no algorithm in the tree returns a
text.

- **A Rust algorithm that returns `string[M]` takes the caller's destination last and answers whether it wrote it**:
  `pub fn f<SceStorage: ListStorage>(args…, sce_text_out: &mut SceString<M, SceStorage>) -> Result<(),
  CapacityExceeded>` (or `Result<(), AlgorithmError>` where it declares `may-fail`), where it was `-> String` (or
  `Result<String, AlgorithmError>`). A host that wrote `let text = f(args);` writes `let mut text =
  SceString::<M, Inline>::new(); f(args, &mut text)?;`, choosing the storage; `text.as_str()` reads it, and
  `<SceStorage as ListStorage>::empty_text()` starts one where the storage is a type parameter.
- **A text past `M` is refused rather than returned**: `CapacityExceeded`, the destination left as it was. A
  `String` was returned at any length before.
- **Another Rust algorithm's call of it is refused** (`expression/unsupported-construct`, "which it writes into a
  destination its caller holds and no algorithm's body hands it on Rust yet"), and so is its call of an algorithm
  that returns a byte string, which did not compile before. Move the call to the host, which holds the destination.
- `sce_portable_bytes::SceString` gains `assign_str` and `clear`, and `ListStorage` gains `empty_text`.

## A Rust statechart takes the text or the byte string an algorithm returns (ADR 0184, D1 and D2)

Landing: the commits that add this section. No committed generated tree changes: no committed statechart makes such a
call.

- **Rust lowers the call the previous section refused.** `<assign location="key" expr="KeyOf(raw)"/>`, with `key` a
  `string[N]` and `KeyOf` returning `string[M]` (or both byte strings), hands the algorithm an empty
  `SceString<M, SceStorage>` (`SceBytes<M, SceStorage>`) in the machine's storage and stores the text into `key`
  once the call has written it. A call that fails leaves `key` as it was and raises `error.execution`. A `bytes`
  parameter is lent the byte string the variable holds, as `&[u8]`. Every other lane and the Interpreter refuse the
  document by the same words as before, naming the lane.
- **The checker holds where the call stands, on every lane.** `M` above `N` is refused where the document is built
  (`expression/unsupported-construct`, "`KeyOf` may return a text of M bytes, and `key` holds at most N"), and so
  is the call anywhere but the whole of an `<assign>` to a variable of its kind: an operand, a guard, an argument, a
  `<log>`'s value ("the text `KeyOf` returns, used as a value"), a variable of the other kind or a record's field.
  A document that wrote one of these was refused on every lane already by the previous section's refusal; it is
  refused by the checker now, at the expression.
- A call through an adapter (the algorithm also takes a record, a list or a value of an enum) is lowered the same
  way: the adapter holds the destination and answers the text. A list of texts or byte strings is still refused,
  "`F(…)`: its parameter N (a list of texts) crosses no Rust adapter yet".

## The C++ https client keys a credential by the pair, and takes the Rust core's behaviour (ADR 0181, step 5)

Landing: the commits that add this section. A C++ host that implements `SCE::Mesh::Https::Credentials` changes the
signatures it overrides; a host that runs only closed machines keys what it keyed before. What the closed client does
on the wire moves to the Rust client core's, each change below.

- **`Credentials` takes the name it proves** (docs/adr/0181, D4): `bearerToken`, `loadInstallSecret`,
  `storeInstallSecret` and `requestKeySeed` take `const CredentialFor &name` where they took `const std::string &peer`.
  `CredentialFor` holds `peer`, the server as before, and `instance`, empty for a machine that is not open, so a host
  that keyed its store by `peer` keys it by `name.peer` and gets the same keys. A host that runs instances keys by
  both, since two instances in one process would otherwise write over each other's secret. `trustSet(name)` is
  unchanged.
- **`ClientHost::instance`** names the instance a machine runs as, when it is an instance of an open machine: every
  exchange then posts to `<base>/sce-mesh/1/<client>/<instance>` and the client joins before it carries anything.
  `Client::start` answers false for an id `isInstanceId` refuses; `drawInstanceId()` draws one for a first start, and
  the host keeps it with the credentials. `ClientEvents::fenced` is told what a fence left of unknown outcome.
- **`ClientConfig::max_body_bytes`** bounds what one send carries, 1 MiB by default, where 64 envelopes did;
  `kMaxBatch` is gone. A `413` of a send of several envelopes sends each again alone, where the batch was halved and
  sent again; a `413` of one envelope alone is refused (the section below, ADR 0181 D13).
- **What the router is told moves to the Rust core's**: `notReady` only when a ready client's exchange fails at the
  transport, its `detail` the words of the failure's kind (`no connection could be opened`) where it was
  `no response (connect): ...`; an envelope of the mailbox that does not decode is raised as row 4 with no
  `position`; a `Retry-After` that names a date is waited until that moment; a `200` without `Sce-Mesh-Epoch` is
  taken nothing of, where its body was raised as row 4. The first poll goes after a wait of no time, the request
  carries no `Accept`, and its fields come in the Rust core's order.
- **What the C++ client keeps of its own** (D7): row 10 for a refused name and a bearer token read for each exchange
  behave as before. The retry policy of `ClientConfig::retry` moved to the router with step 10 (the section below).

## A generated C++ machine runs as an instance of an open machine (ADR 0181, steps 4 and 6)

Landing: the commits that add this section. A deployment that declares an open machine (`instances: open`) is
generated for C++ where the open machine is the one generated; every other machine of it is refused as before
(`mesh/codegen-open-instances-unsupported`).

- **`MeshEnvelope::instance`** (`std::optional<std::string>`, envelope key 21) names the instance that sent an
  envelope, and `MeshEnvelopeCodec` writes and reads it. An aggregate that lists every field of `MeshEnvelope` adds
  it; one that sets fields by name keeps working, the field empty.
- **The router of an open machine** is constructed as every generated `TransportRouter` is, from its engines and a
  `ClientHost`, whose `instance` the host sets to the id it keeps (`drawInstanceId()` at a first start). `init()`
  answers false when the host gives no id or one `isInstanceId` refuses, and, for a machine that is not open, when it
  gives one. Every envelope the router sends names the instance, and a fence is raised to the machine as
  `error.communication` with `reason` `outcomeUnknown` (section 16.7 row 20), once for each request or envelope it
  ended, none of which is sent again.
- **Only `receipt: transport`.** A C++ instance under `receipt: durable` or `persistence: checkpoint` is refused as
  every C++ machine under them is (`mesh/codegen-durable-receipt-unsupported`).

## The generated C++ router sends again what its https client hands back (ADR 0181, step 10 and D12)

Landing: the commits that add this section. The binding's `retry:` on an `https` binding is the router's, as the Rust
router's is; the client keeps no retry policy of its own. A generated router changes nothing for its host. A host that
builds `SCE::Mesh::Https::Client` itself changes what it sets.

- **`ClientConfig::retry` is gone**, and with it `Https::RetryPolicy`. `ClientConfig::backoff`
  (`std::optional<Https::LaneBackoff>`: `initial`, `multiplier`, `max`, `jitter_pct`) holds what the policy gave the
  lanes, the waits after a failed exchange; none keeps the reconnect defaults, as no `retry` did.
- **What no exchange took goes back to the router.** `ClientEvents::unsent` (`MeshEnvelope`, `RetryAttempts`, the
  words of why) is told each envelope no answered exchange took, with the attempts it was offered with;
  `Client::offer(env, attempts)` takes them, none for a first send. A host that sets no `unsent` gets section 16.7 row 2
  through `fault`, as a client without a policy did; the client raises row 3 no more.
- **`RetryingDispatcher::handedBack`** counts such a hand-back on from its attempts, sends it again after the policy's
  next wait with the attempts made (`CountedDispatcher`), and raises row 3 past the last retry, every attempt counted.
  A send that every exchange hands back was a first failure each time before, sent again at the first wait for as
  long as that lasted; it is row 3 after the policy's attempts now. Only a failure and a status that says the request
  may be taken later are handed back; a final status is refused (the section below).

## An https send ends as the class of its status says (ADR 0181, D13)

Landing: the commits that add this section. A status the server answered is of one class, held by
`tests/mesh/https_status_classes.json` in Rust and C++; SCE_MESH.md section 22.4 gives each class's statuses and
what becomes of what the request carried. A generated router changes nothing for its host.

- **A final status gives the send up at once.** A `404`, a `400` and every status of no other class end each envelope
  the request carried as section 16.7 row 3 under the binding's retry policy, the refused send counted on from its
  attempts, or row 2 without one, with `transport_error` `HTTP <status>`; they were handed back and sent again until
  the policy ran out. `408`, `421`, `425`, `500`, `502`, `504` and `506` to `599` are handed back as before.
- **A refused credential goes again once.** A `401` that gives no fresh value sends what it carried once more under
  the credential as it then stands, that send counted; a second `401` of it is final. A binding without `retry:`
  therefore makes two sends before row 2.
- **Rust: `LinkEvent::Refused(peer, envelope, attempts, status)`** is told for each envelope a final status refused.
  The link gives it to `Endpoint::peer_refused`, a failure that is not retried; a host that hands link events to its
  endpoint itself calls that rather than `transmit_failed`. A host that matches `LinkEvent` exhaustively adds its
  arm.
- **A refused envelope under `receipt: durable` is a dead letter.** The Rust endpoint holds it no more and raises its
  row once, where it was held and sent again for as long as its server refused it; a restore from a checkpoint sealed
  after the refusal does not send it again.
- **The browser node publishes `{ tell: "refused", peer, envelope, status }`** once its store let the envelope go,
  where it published `{ tell: "refused", peer }` and kept the envelope to carry again. A page that keeps what it sent
  until it is carried drops it on this event.
- **C++: `ClientEvents::refused`** (`MeshEnvelope`, `RetryAttempts`, the words `HTTP <status>`) is told the same;
  the generated router gives it to `RetryingDispatcher::refusedBack`, which ends a retry of the id still pending and
  raises row 3 with the refused send counted. A host that builds `Https::Client` itself and sets no `refused` gets
  row 2 through `fault`, as one that sets no `unsent` does.

## A Rust view keeps the entry of a known identity in a field, and reads each chain once (ADR 0180, step 6, D6)

Landing: the commits that add this section; the Rust goldens and generated trees are regenerated after them. What a
codec reads, refuses and writes does not change.

- **`<sce:known id="..." keep="<field>"/>` names a field of the codec's view** that holds the last entry of that
  identity the chain held, a `Maybe` of the entry's view (`.as_option()`), none where the chain held none. A
  consumer that kept an entry by identity in its hook reads the field after the read instead; the hook is shown each
  entry as before. The name may not be one of the codec's fields, `body`, or another kept identity's
  (`validation/attribute-rule-violated`). Go, Python, Kotlin, Swift, C++ and C11 refuse such a document by name,
  as they refuse a chain's admission.
- **`walk_chain` and `walk_chain_with` answer `ChainScanned { count, first_end }`** where they answered the count:
  a caller that wrote a call by hand reads `.count`. They hand each entry they count to their judge, which a
  printed view's read now makes as a struct of its own with an impl of `Judge` for the entry, never a function.
- **`NonEmptyListView::from_scan(list)` is `NonEmptyListView::scanned(list, first, first_end)`**: the first
  entry the scan kept and where it ended, which the scan answers, so the list is not read again.
- **`membership::place_first_in` is `membership::place_noted`**, and `Chain::from_scan` is new: both refine a
  view's chain by what its scan noted (`ChainNotes`), not by walking the list. Each membership's key type
  implements `NotedKey`, its place among the kinds the scan notes. `Chain::new`, `place_first` and `OfKind` are
  as before, for a list a value holds.
- **`ChainAdmit` gains `keeping` and `identity`, and `KeptEntry`**, by which a view's table states where it
  keeps each entry.

## A Rust codec's encode reads its own forms, and a consumer's type fills the parts (ADR 0180, step 6, D5)

Landing: the commits that add this section; the Rust goldens and generated trees are regenerated after them. The
bytes every encode writes do not change. A consumer regenerates its Rust codecs. A CBOR or a content-line codec is
unchanged.

- **`{Codec}Source` presents each field in the type `{Codec}Parts` holds it in**, in an `Option` where a gate
  leaves it out and as the member of its group where a gate decides it with others:
  - a byte string is `Bounded<FrameRun<'_>, MAX, MIN>`, where it was `Bounded<impl ByteRun, MAX, MIN>`;
  - an embedded body is the body's parts, `{Body}Parts`, where it was any source of the body;
  - a list is `Bounded<FrameSlice<'_, {Entry}Parts>, MAX>`, the entries' parts in a slice, where it was a
    `BoundedIter` over sources of the entries;
  - the arm of a variant (`body()`) is `{Codec}PartsBody<'_>`;
  - a number, a flag and a text are as before.

  A consumer's `impl {Codec}Source for T` fails with `E0053` (an incompatible type for the trait) at each accessor
  whose type moved: return the parts' type. A value held in a `Bytes` is `Bounded::lent(&bytes)`; a list of the
  entries' parts is `Bounded::new(FrameSlice::new(&entries[..]))`.

  ```rust
  impl CodecRepeatBasicSource for Fragments {
      fn frags(&self) -> Bounded<FrameSlice<'_, CodecRepeatElemParts>, 32> {
          Bounded::new(FrameSlice::new(&self.0[..])).expect("the sender holds at most 32")
      }
  }
  ```

- **`{Codec}Parts::of(&src)` is the one way a consumer's value reaches the encode**: it reads each accessor once
  into the parts, and the parts' `encode(w)` writes them. `{Codec}Wire::encode_source(src, w)` is gone: write
  `{Codec}Parts::of(&src).encode(&mut sink)`. `{Codec}EnvelopeParts::of` makes the envelope's parts from any
  `{Codec}EnvelopeSource` likewise.
- **The codec's own forms are written through `{Codec}Wire::encode_form`**, over `{Codec}Form`, a trait the
  documentation hides and the runtime's `__private::Form` seals: the owned value, the view and the parts implement
  it, and no type of a consumer's can. `{Codec}Wire::measure`, `write_window`, `tag_of` and `input_{i}` take a
  form of the codec's own: hand them `{Codec}Parts::of(&src)` where they took a consumer's type. A function of a
  consumer's own bounded by `S: {Codec}Source` that called `encode_source` takes the parts instead.
- **The writers are renamed**: `write_source`, `write_source_in` and `count_source` of a printed codec are
  `write_printed`, `write_printed_in` and `count_printed`, and a codec read by its table has none, each of its
  forms written by its table. `{Codec}VariantSource`, the arm a form holds, is `{Codec}VariantForm`.
- **An arm's entry is handed parts**: `encode_{arm}(&envelope, &body, w)` takes the envelope's parts
  (`{Codec}EnvelopeParts`) and the parts of the arm's body, where it took any source of each, and `count_{arm}` is
  generic over nothing. A sender that made the envelope's parts already, as the example of ADR 0171 decision 2
  does, makes the body's parts where it made the body.
- **`Gathered` is gone, and `FrameRun` holds a run of slices**: `FrameRun::new(&[FrameBytes::new(first),
  FrameBytes::new(second)])` holds the slices in order, `FrameRun::one(&bytes)` one slice and `FrameRun::empty()`
  none; `Bounded::new` holds a run to the field's bound by its bytes, as it held a `Gathered`. A consumer that
  wrote `Gathered::new(&[first, second])` writes `FrameRun::new` over the slices as `FrameBytes`. Two runs are
  compared by their bytes, as two `Gathered` were. A codec whose parts were read from its source presented one
  slice (ADR 0171, decision 7); every codec now presents a run.
- **A CBOR or content-line codec's encode is `encode_form` too**: `{Codec}::encode_source(src, w)` of a CBOR codec
  and `{Codec}Wire::encode_source(src, w)` of a content-line codec are `encode_form`, so every codec's encode has
  one name. They still take any `{Codec}Source`, as no table states either; a call renames, and nothing else moves.

## ADR 0155's table walker is removed from the Rust runtime (ADR 0180, step 7)

Landing: the commits that add this section. No generated code has named what it removes since ADR 0180's step 3,
so a consumer that regenerated at that step or later has nothing to change, and no codec reads, refuses or writes
otherwise. A consumer that wrote against ADR 0155's walker by hand moves to the items below, each in
`sce_forge_runtime::table` unless named otherwise; the vocabulary of rows (`Bits`, `Gate`, `Source`, `Span`,
`Carry`, `ChainTable`, `ROW_INPUTS`) stays where it was, re-exported from `sce_forge_runtime::codec`.

- **`FieldTable` is `CodecTable`**, the table of a value's `#[repr(C)]` layout, made by
  `CodecTable::new(key, size, align, rows)` and checked there. Its rows are `CodecRow`s of a `Form`, gated by
  `CodecRow::gated`, a number kept by `keeping` and derived by `deriving`: `Row` and `Read` are `CodecRow` and
  `Form`, `Derive` and `Derived` are `Derivation` and `DerivedFrom`, and `TABLE_ROWS` is `KEPT_NUMBERS`, the
  numbers a table keeps for the rows after the ones that read them, a table holding any number of rows.
- **`TableOut`, `TableSource` and `ArmSource` are gone with nothing in their place**: the interpreter reads into and
  writes from a value at the places its table states, through `TableType` (`TableType::TABLE`) and
  `TableLayout<'f>`, which are sealed and which the generator alone implements, beside the value. A consumer's value
  reaches an encode by filling the codec's parts (`{Codec}Parts::of`, ADR 0180 step 6, D5).
- **`DynSink` is `ErasedSink`**, the sink the interpreter writes through; a caller hands an entry point its own
  `SceSink`.
- **`read_table`, `write_table` and `write_table_arm` are the entry points**: `read`, `read_hooked`,
  `read_handed`, `read_in_place` and `read_in_place_handed` read, `write`, `write_setting`, `write_total` and
  `write_total_setting` write, and `measure` and `measure_setting` count, each generic over the value's type. A
  codec's own methods (`decode`, `encode`, an arm's `encode_{arm}`) call them, and are what a consumer calls.
- **`ChainEntries`, `HeldEntries` and `read_chain_table` are a chain's row**: a chain is `Form::Chain` of its
  codec's table, read and written by the entry points, its rule the `codec::ChainScanTable` over its `ChainTable`;
  a view's printed scan of a chain is `codec::walk_chain_with` over the same rule. A chain a table states carries
  nothing from one entry to the next; a chain that carries a value is read by its rule as a type
  (`codec::ChainRule`).
- **`VariantTable`, `VariantArm`, `VariantDefault` and `ArmAt` are `VariantRows`**: the known arms as `ArmRow`s
  by ascending tag, each body an `ArmBody`, and `Otherwise` for a tag no arm names, made by `VariantRows::new`.
  `VARIANT_ARMS` is gone: a variant holds at most 255 known arms, the most its enum's byte names.

## A text is read into a value by its codec's grammar, and a refusal says where (ADR 0163, D12)

Landing: the commits that add this section. A statechart reads a text with `<sce:lift codec="Alias">` by the grammar of
an imported text codec on Rust; every other lane and the Interpreter refuse it by name
(`codegen/text-codec-not-served`). A lift by a schema reads JSON as before.

- **A new refusal code, `unexpected` (17).** `sce:std/lift/refusal_code.scxml` declares it in its third revision: where
  a reader by a grammar stands, the text holds nothing it reads there. No JSON lift answers it. A host that matches the
  refusal code exhaustively, in Rust (`Code`), C++ (`RefusalCode`) or any other runtime, adds its arm; 15, 16 and 18
  are still no code's.
- **The refusal record's second revision has `offset`** (`optional<uint32>`), the byte offset in the text of the place
  refused, given by a lift that reads a text by a grammar and absent from every other refusal. A host that reads the
  record by its fields reads it as optional; one that builds the record itself leaves it absent.
- **Rust: `sce_forge_runtime::grammar::json::Step` is `sce_forge_runtime::grammar::Step`**, re-exported at its old path, so
  a host that names either compiles unchanged. A print's pointer is written as before.

## A held list is moved into another storage where it stands, through a drain

Landing: the commits that add this section (`3632ffcb9f`, `96e85e2d7d`, `5d2ab85ce5`), trees `ca6d8f3cae`. Moving a
lent value to its owned form (`try_into_owned_in`) used to copy a whole inline list several times in its frames, so a
list of large entries could overflow a thread's stack in a debug build. Its entries now move one at a time out of the
list where it stands.

- **`SceList` has two new required items, `type Drain<'a>` and `fn drain(&mut self)`.** A consumer that implements
  `SceList` for its own storage adds them. The drain sets the list's count to 0 before anything moves, hands the entries
  out in order, and drops on its own drop the ones it did not hand out, as `Vec::drain(..)` does; a `Vec` returns
  `Vec::drain(..)`.
- **`sce_portable_bytes::BoundedList::drain(&mut self)` and `sce_portable_bytes::Drain` are new.** `into_iter` and
  every other existing method behave as before.
- **`storage::try_project_list(src, f)` is new**, the projection of a held list into another storage. Generated code
  calls it for a chain's and a placed list's entries.
- **`storage::try_collect_bounded` and `storage::try_collect_lawful` take a held list** (`HeldList`), not any
  `IntoIterator`. Generated code passes a held list already. A consumer that passed an array, a range or an iterator
  calls `storage::try_collect_list`, which still collects any sequence, and then builds the `Bounded` from the result.
- Regenerate: the generated `try_into_owned_in` of a chain calls `try_project_list` where it called
  `try_collect_list`. Code that compiled against the old tree compiles against the new one.

## A held list is projected where what holds it stands: a gated list, a chain, two lists of one count

Landing: the commits that add this section. `try_into_owned_in` read a list that may be absent out of its `Maybe`
(`into_option`), a chain out of its refinement (`into_inner`, `into_parts`) and two lists of one count out of their
pair (`into_parts`) before it projected the list, each read a copy of the whole list in a frame of a debug build. Each
is now handed to its projection once and drained where it stands.

- **`codec::try_collect_optional`, `codec::try_collect_held` and `codec::try_collect_aligned` are new**, with the
  traits they are generic over, `codec::HoldsDecoded`, `codec::ProjectsInPlace` and `codec::MayHold` (the module
  `project`). Only the runtime's holders implement `ProjectsInPlace`: a consumer names it in a bound and does not
  implement it.
- Nothing is removed or changed: `try_collect_bounded`, `try_collect_lawful`, `try_project_list`, `into_option`,
  `into_inner` and `into_parts` behave as before.
- Regenerate: the generated `try_into_owned_in` calls the three where it read the list out first. A chain whose owned
  entries no longer say the kinds its arm names is `Err(CodecError::PresentIfMismatch)` where it panicked; a
  projection keeps each entry's identifier, so no generated projection reaches it. Code that compiled against the old
  tree compiles against the new one.

## A Rust `Maybe` needs a drop only where its value does

Landing: the commit that adds this section. `sce_forge_runtime::table::Maybe<T>` had a `Drop` of its own, so every
view and every lent value that held a gated field needed a drop, whatever the field held. Where such a value was a
temporary of a block's tail expression and borrowed a buffer the block owned, Rust 2021 dropped it after the buffer,
and the build refused the block (E0597, the buffer does not live long enough) where the same field held as an
`Option` compiled. A `Maybe` now drops its value as an enum drops its arm, and has no `Drop` of its own.

- **Nothing is removed or changed in the API**, and the size, the alignment and the place of the flag and the value
  are as before, so a table states a `Maybe` as it did and no generated tree changes. Code that compiled against
  the old runtime compiles against the new one.
- **`core::mem::needs_drop::<Maybe<T>>()` is `needs_drop::<T>()`.** A view whose fields need no drop, a gated
  number, a frame's byte string or text and a list read as the frame it lies in, needs none, and a block may end in a
  `match` on a `Result<Option<View<'f>>, _>` that borrows a buffer of the block. A consumer that bound such a
  temporary to a `let` before the block ended, or moved the buffer out of the block, only to satisfy the borrow
  checker may write the block back as it read.
- **A value that holds an inline list still needs a drop where the list's entries do**: `BoundedList<T, N, Inline>`
  drops the entries it counts, so its drop reads them and is checked against what they borrow. A value at the lent
  profile whose inline list holds entries that borrow from the frame is still dropped after a buffer of the block
  whose tail made it; bind it to a `let` inside the block, or read the frame as the codec's view, whose lists hold no
  entry.

## SCE's one slot index is 64 bits and retires a slot that would wrap (ADR 0154, as accepted)

Landing: the commits that add this section (ADR 0154, accepted 2026-12-05; ADR 0111 D4, "Amended 2026-12-05: one
generational index"). A consumer that generates a buffer pool or a bounded collection regenerates it, and the generated
C11 and Rust of a machine that holds a map compile against the new runtime unchanged.

- **One type, one layout, in both runtimes.** `sce_portable_bytes::SlotIndex` (re-exported by `sce_rust_runtime`) and
  C11's `sce_slot_index_t` (`sce/slot_index.h` of the C runtime) are `{ slot: u32, reserved: u32, generation: u64 }`,
  16 bytes laid out alike on every target: the number at offset 0, a word that is always zero at offset 4 and the
  generation at offset 8. A host that passes a slot index across a C ABI reads one set of bytes in both languages.
  Build one with `SlotIndex::new(slot, generation)` (C11 `sce_slot_index(slot, generation)`); `SlotIndex::NONE`
  (`sce_slot_index_none()`) names no slot. The names `SlotIndex`, `slot` and `generation` are kept; code that read
  `generation` as a `u32` widens it, and code that built the struct by its fields builds it with `new`.
- **`MapSlot` is `SlotIndex`.** `MapSlot { index, generation }` is gone: its number is `slot`, and
  `MapStorage::Generation` is `u64` in `Lent` and `LentIndexed`, so a position of a lent map is `MapCursor<u64>`
  and `MapCursor::<u64>::slot()` answers its slot. A slot of a lent map is eight bytes larger before alignment.
- **A slot that would wrap is retired.** A slot freed at the generation before `SlotIndex::RETIRED` (C11
  `SCE_SLOT_GENERATION_RETIRED`, `u64::MAX`) is retired: no put or lending takes it again and it counts as taken
  toward the limit. A lent map whose every slot was taken and whose free list is empty answers `full` below its limit;
  a pool's retired slot answers no state. No uptime reaches it, but a host that sets a generation itself, in a test,
  sees it.
- **A buffer pool's index.** A generated Rust pool names the runtime's type (`pub use ::sce_portable_bytes::SlotIndex`),
  so **the crate that compiles it depends on `sce-portable-bytes` directly** (with `default-features = false` on a
  target without an allocator); a re-export through `sce-rust-runtime` does not answer the absolute path, and a crate
  without the dependency fails with `E0432` at the `pub use`. The generated file's header says so; `Slot<S, G>` of a lending pool is `Slot<S, u64>`. A
  C11 pool's `<pool>_slot_index_t` is `sce_slot_index_t` and its header includes `<sce/slot_index.h>`. A `shared`
  pool's generation word is 64 bits: an atomic word where the target has 64-bit atomics, and on one that has none
  (`thumbv7em`, ARMv6-M) the deployment's critical section, so a Rust build there needs the `critical-section` crate
  even where its 32-bit words are atomic, and a C11 build defines `SCE_POOL_NO_ATOMIC_64` and links
  `_sce_critical_enter` and `_sce_critical_exit`; with 64-bit atomics it links `sce_atomic_load_acquire_u64` and
  `sce_atomic_store_release_u64` beside the 32-bit intrinsics.
- **C11: a map whose host lends its slots.** `SCE_MAP_DECLARE`, `SCE_MAP_NESTED_DECLARE` and `SCE_SET_DECLARE` declare
  beside `<map>_t` the lent map `<map>_lent_t` and its slot `<map>_lent_slot_t`: `<map>_init_over(&map, seed, slots,
  len, c)` keeps no index, `<map>_init_over_indexed(&map, seed, slots, len, cells, cells_len, c)` keeps one, each
  `false` past the bound or over short runs; `<map>_lent_put`, `<map>_lent_put_slot`, `<map>_lent_remove` and
  `<map>_lent_put_entry` write it, the `sce_map_*` reads read it, and `sce_map_put_slot`, `sce_map_slot_of`,
  `sce_map_slot_at` and `sce_map_at_slot` name its slots as `sce_map_slot_t`. A generated algorithm takes it by its
  core as any map. `sce_map_layout_t` gains four members at its end (`storage`, `runs_offset`, `generation_offset`,
  `owned`): a layout written by hand rather than by the macros names them, `SCE_MAP_OWNED, 0u, 0u` and its own layout
  function. A map that holds its own arrays keeps its size and its layout.
- **A bounded collection's handle is the same index** (ADR 0154 as accepted, item 6). Its packed `u32` (a 16-bit slot
  and a 16-bit generation, masked on a wrap) is gone, and the committed Swift static-datamodel tree that holds
  `BcIndexedTable`, `BcRecentTable` and `LocalSubTable` is generated again with it. Rust:
  `<Name>Handle` is `::sce_forge_runtime::portable::SlotIndex`, so `handle.slot()`, `handle.generation()` and
  `handle.raw()` become the fields `handle.slot` and `handle.generation` (a `u64`), and `<Name>Handle::new(slot,
  generation)` takes a `u64`. C11: `<name>_handle_t` is `sce_slot_index_t`, the header includes
  `<sce/slot_index.h>`, `<name>_handle_pack`, `<name>_handle_slot` and `<name>_handle_generation` are gone for
  `sce_slot_index` and the fields, and a refused insert or a missed `_find_by_index` names
  `sce_slot_index_none()` where it held `raw = 0`. C++: `<Name>Handle` holds `slot`, `reserved` and
  `generation` (`std::uint64_t`) laid out as `sce_slot_index_t`, with `make(slot, generation)` and `none()`;
  `raw`, `slot()` and `generation()` are gone. Go: `<Name>Handle` is a struct with the fields `Slot` and
  `Generation` (`uint64`) and `New<Name>Handle(slot, generation)`; a refusal answers `<Name>HandleNone`. Kotlin:
  `data class <Name>Handle(val slot: UInt, val generation: ULong)`, no `raw` and no `pack`. Python: the frozen
  dataclass holds `slot` and `generation`, no `raw` and no `pack`. Swift: `<Name>Handle(slot:generation:)` with a
  `UInt64` generation, no `raw` and no `pack`. On every backend a remove or an eviction that would move a slot to
  the retired generation retires it, an insert never takes a retired slot, and a retired slot counts as taken toward
  the capacity, so `len` below the capacity can answer `full`; under `oldest-wins` an insert is refused only when
  every slot is retired. The capacity may be any `u32` below `0xFFFFFFFF`, where it had to fit 16 bits.
- **`oldest-wins` evicts the oldest entry** (ADR 0154 as accepted, item 7). A full bounded collection under
  `oldest-wins` evicted its lowest occupied slot and now evicts the entry inserted longest ago and still held, on
  every backend: into two slots, the fourth insert kept the second entry and evicted the third, and now keeps the
  third and evicts the second. A consumer that relied on the old order sees the other entry evicted; the operations
  and their signatures do not change. C11: under `ordering="insertion"`, the default, whatever the overflow policy,
  `<name>_t` gains `order_link[<NAME>_CAPACITY]` (`sce_slot_order_link_t`, 8 bytes a slot) and `order`
  (`sce_slot_order_t`) at its end and its header includes `<sce/slot_order.h>` of the C runtime; zeroed
  storage is still an empty table, so a table in static storage needs no init. Rust: the table holds
  `::sce_forge_runtime::portable::SlotOrder<CAPACITY>`, two `u32` a slot. The other backends hold two links
  a slot privately. The committed Swift static-datamodel tree is generated again, and gains `BcWindowTable`.
- **A collection is walked in the order its entries were inserted in** (ADR 0154 as accepted, item 7). Under
  `ordering="insertion"`, the default, every backend's iteration (Rust `iter`, C++ `begin`/`end`, C11
  `<name>_foreach`, Go `ForEach`, Kotlin `iterator`, Python `__iter__`, Swift `makeIterator`) and an algorithm's
  `<sce:foreach>` over the collection visit its entries oldest first, whatever its overflow policy, where they
  visited its occupied slots in slot order: after inserts a, b and c, a remove of a and an insert of d into a's
  slot, they visited d, b, c and now visit b, c, d. A consumer that read the slot order sees the insertion order.
  Each
  collection names its walk: Rust `first_slot`, `next_slot` and `walk`; C++ `first_slot` and `next_slot`
  (`std::optional<std::uint32_t>`); C11 `<name>_first_slot` and `<name>_next_slot`, `<NAME>_CAPACITY` naming no
  slot; Go `FirstSlot` and `NextSlot`, each with an ok flag; Kotlin `firstSlot`, `nextSlot` and `walk`; Python
  `first_slot`, `next_slot` and `walk`; Swift `firstSlot()`, `nextSlot(after:)` and `walk()`. An algorithm's
  loop over a collection is generated as that walk, so the committed Swift `AlgorithmBcIterMinimal` is generated
  again. The runtimes add `SlotOrder::after` (Rust) and `sce_slot_order_after` (C11).
- **A sorted collection is walked in the order of its key** (ADR 0154 as accepted, item 7). Under
  `sorted-by(index-by)` every backend's walk, iteration and `<sce:foreach>` visit the entries in ascending order
  of the index field, and entries of equal keys in the order they were inserted in, where they visited the
  occupied slots in slot order: after inserts of the keys 3, 1 and 2 into an empty table they visited 3, 1, 2 and
  now visit 1, 2, 3. A sorted collection now keeps the same list as an insertion-ordered one (C11: `order_link`
  and `order`, and the header includes `<sce/slot_order.h>`), and an insert into it searches that list from its
  tail, O(n) in the entries held. The runtimes' order is renamed: Rust `InsertionOrder` is `SlotOrder`, with
  `oldest` as `first`, `newest` as `last`, `push_newest` as `push_last`, and `before`, `link_after` and
  `insert_ordered` added; C11 `sce/insertion_order.h` is `sce/slot_order.h`, `sce_insertion_order_t` and
  `sce_insertion_link_t` are `sce_slot_order_t` and `sce_slot_order_link_t`, and each `sce_insertion_order_*`
  function is `sce_slot_order_*` (`oldest` as `first`, `newest` as `last`, `push_newest` as `push_last`, with
  `before`, `link_after` and `insert_ordered` added). A sorted collection whose index field is a float, a
  boolean, a text or a byte string is refused with the new `collection/ordering-sorted-index-not-orderable`; one
  over an integer or an enumeration is generated as before. The committed Swift static-datamodel tree is generated
  again, and gains `BcSortedTable`.
- **The saved link table.** When ADR 0111's link table lands, its saved form writes each entry's generation as the 64
  bits of `SlotIndex`, as a 64-bit integer is saved, and a restore that would advance an entry to the retired
  generation restores it retired. No saved form written before this landing holds one.

## A Rust view's chain scan is handed what it judges each entry by as a value (ADR 0195, decision 2)

Landing: the commits that add this section. Every generated Rust view that scans a chain changes, so a consumer
regenerates; what a view reads, refuses, shows a hook and holds does not change.

- **`walk_chain` and `walk_chain_with` take the judge as a value**: `walk_chain::<W, C, H, K>(reader, hook, scan,
  judge)` and `walk_chain_with::<W, H, A, K>(reader, rule, hook, scan, judge)`, with `judge: Option<&mut dyn
  Judge<W::Entry<'f>>>`. Code that calls them by hand drops the `_` it gave for `J` from its turbofish, and passes
  `None` where it passed `&mut ()` and `Some(&mut judge)` where it passed `&mut judge`. A generated view passes
  `Some(&mut _law)` or `Some(&mut Noted { .. })`, and `None` where it judges nothing.
- **The scan calls its judge through a trait object.** A tool that bounds an image's stack and resolves an indirect
  call by the callees it is told adds this one: `Judging::judge` and the `Noted::judge` of each read the generated
  tree declares beside a scan. A scan that judges nothing calls nothing, and every chain of one entry walk, hook and
  admission is scanned by one instance whatever each site notes.

## A printed Rust view whose read reaches no chain is read by one body (ADR 0195, decision 1)

Landing: the commits that add this section. Every printed Rust view no read of which reaches a `<sce:tlv-chain>`, its
own or one of a codec it holds, changes text, so a consumer regenerates; no public declaration changes.

- **Its body is `read`, and `read_with` is `read` whatever the hook.** `read_with<H>` keeps its signature and its
  hook trait's bound, and is `#[inline(always)]` `read`; the attribute its sites give the body is `read`'s. A view
  whose read reaches a chain, and a view read by its table, read as before. Code that names either is unchanged; a
  tool that reads a symbol table finds the body under `read`, one function where there was one per hook type.

## A byte string's text is written by a generic over its bound (ADR 0192 D5)

Landing: the commit that adds this section. `sce:std/text/base64url_32` and `sce:std/text/hex_32`, which wrote the
text of a byte string of at most 32 bytes, are removed. The standard library writes the text at any bound instead,
by documents generic over the bound N of the byte string they take (ADR 0166): `sce:std/text/base64url`,
`sce:std/text/hex` and `sce:std/text/base32`, and reads a base64url text back by `sce:std/text/base64url_bytes`,
generic over the bound M of the text.

- **An import names the bound.** Where a document imported
  `<sce:import kind="algorithm" src="sce:std/text/base64url_32.scxml" as="Base64url"/>`, it writes
  `<sce:import kind="algorithm" src="sce:std/text/base64url.scxml" as="Base64url">` holding
  `<sce:bound-arg name="N" bound="32"/>`, and the same for `hex`. A call by the alias is written as before, and the
  return's bound at N = 32 is the one the removed documents stated (`string[43]`, `string[64]`), so a variable that
  held the text holds it still.
- **The unit is the instance's.** Rust generates one unit per instance a set imports, named for the generic and its
  argument, where it generated `base64url_32` and `hex_32`; a host that called the Rust function by its old name
  calls the instance's (the name the manifest's `instances` gives each unit). Every other lane refuses an
  instance's unit by name (`generate/unsupported-feature`), as it refused a text built in a buffer.
- **A parameter states the bound it takes** (ADR 0192 D3): a call that hands an instance at N a byte string whose
  bound the build does not know to be at most N is refused (`expression/type-mismatch`), where the removed
  documents took any byte string and refused one past 32 bytes when it was called.

## A view's operators are a runtime feature of their own: `view-maintenance` (ADR 0151, D4)

Landing: the commit that adds this section. `sce_forge_runtime::view_maintenance`, the operators the circuit of a
view document is printed over, is compiled under the runtime's new `view-maintenance` feature, which turns on
`alloc`, where it was compiled under `alloc` alone. Nothing a view prints, maintains or answers changes.

- **A crate that prints a view asks for the feature.** A crate that compiles a view's unit, or a machine that holds a
  view (`<data sce:view>`), names `view-maintenance` where it named `alloc` for it:
  `sce-forge-runtime = { ..., features = ["view-maintenance"] }`, or `"sce-forge-runtime/view-maintenance"` in the
  feature of its own that turns the heap tier on. Without it the unit's `use ::sce_forge_runtime::view_maintenance`
  does not resolve. The unit names the feature in its `Runtime:` header line.
- **A crate that turns on `alloc` and prints no view compiles none of the operators**, and links nothing they
  call, such as the floating remainder of a view's expression (`fmod`, `fmodf` on a target whose `core` takes them
  from the C library). Nothing changes in how it is written.

## A lending driver is a body of the seam `sce:std/link/link_lend` over its stack (ADR 0170, order step 5)

Landing: the commits of ADR 0170 order step 5, `a9d1e589fa3` to `04768018f3b`. The world below a batching link that
lends its slots was a set of three host operations the pump called itself. It is now the world of the seam
`sce:std/link/link_lend.scxml`, and the pump runs a body of that seam, proved against its contracts
(`sce-codegen formal seams`), over it. What the stack is asked is the same three questions; who decides when a slot
returns to the pool is the proved body, and a slot the stack still reads never returns whatever a body does.

- **Rust.** The trait `LinkLend<T>` (`tx_ready`, `tx_lend`, `tx_completed`) and the enum `Lending` are gone. A
  stack implements `LendStack`: `accepts(&mut self) -> bool` where `tx_ready` was; `send(&mut self, index:
  SlotIndex, range: &[u8]) -> LendOutcome` where `tx_lend` was, answering `Held`, `Done` or `Refused` (a refusal
  is an answer now, where it was `Err(LinkError)`); and `finished(&mut self, index: SlotIndex) -> LendOutcome` where
  `tx_completed` was, asked about one range the stack holds rather than polled for any. The pump takes a body and a
  world: `instance.pump(&mut body, &mut LendWorld::new(stack))`, where it took the lender. The body is
  `link_lend_bodies::LoopbackLinkLend` unless the consumer proves one of its own; `LinkLend<W>` is now the seam's
  generated operations trait, and `LendOutcome`, `LendCompletionPayload` and `LinkLendWorld` are re-exported at
  the crate root. A `Driver` is a `LendStack` as it was a lender, done with each range when its `tx` returns.
- **C11.** `sce_link_lend_ops_t` (`tx_ready`, `tx_lend`, `tx_completed`), `sce_link_lender_t` and
  `sce_link_lending_t` (`SCE_LINK_LENDING_DONE`, `_HELD`, `_REFUSED`) are gone. A stack fills
  `sce_link_stack_ops_t`: `accepts`, `send(self, index, range)` answering `LEND_OUTCOME_HELD`, `_DONE` or
  `_REFUSED`, and `finished(self, index)`. The program makes the world once, `sce_link_lend_world_init(&world,
  &ops, stack)`, and the body with the seam's generated init, and calls `sce_link_pump(instance, &lend, &world)`
  where it called `sce_link_pump(instance, lender)`. `link_batch.h` includes the seam's generated
  `seams/generated/link_lend.h`, and a program defines the seam's world calls over `struct link_lend_world` once,
  by `SCE_LINK_LEND_WORLD_CALLS`. A copying driver's world is `sce_link_copying_world(&world, driver)`, where it was
  `sce_link_copying_lender(driver)`.
- **A slot index or a range length past 32 bits** is refused by the pump and its slot returned, since the seam names
  a range by a `uint32` index and length; the pools the generator writes never reach it.

## A field may be a QUIC variable-length integer: `sce:bit-size="quic-varint"` (ADR 0198)

Landing: the commit that adds this section. No byte any existing codec writes or reads changes, and no generated or
runtime name it uses is renamed: `vle` keeps its model, its names and its runtime functions.

- **Each runtime gains one read and one write of a QUIC integer for every unsigned width** (RFC 9000 §16), which a
  codec that uses `quic-varint` calls: `read_quic_varint_u8` to `read_quic_varint_u64` and
  `write_quic_varint_u8` to `write_quic_varint_u64`, spelled by each language's rule (`ReadQuicVarintU16` and
  `codec.WriteQuicVarintU16` in Go, `readQuicVarintU16` and `writeQuicVarintU16` in Kotlin,
  `sce_forge_cursor_read_quic_varint_u16` and `sce_forge_writer_write_quic_varint_u16` in C11,
  `readQuicVarint(UInt16.self)` and `appendQuicVarint(_:to:)` in Swift). A value past the type, or a `uint64` one
  past 2^62 - 1, is `VleWidthOverflow`; an input that ends inside one is `NeedMoreBytes`. A consumer that runs a
  generated codec against a runtime of an older pin builds no `quic-varint` codec, and every other as before.
- **A codec that writes a `uint64` `quic-varint` the value presents states `sce:encode-may-fail="true"`**, and its
  encode refuses a value past 2^62 - 1 with `VleWidthOverflow` before it writes a byte; one of `uint8`, `uint16` or
  `uint32` does not on its account.
- **A Rust crate that matches on `sce_build`'s `RefusalKind` meets one more kind**, `VarintOutOfRange`, and
  `EncodeFailure::ALL` holds `VleWidthOverflow`; a match without a wildcard arm adds them.

## A cold codec is a table only where its table is the smaller: `ColdCodecs::Smaller` (ADR 0203)

Landing: the commit that adds this section. A build that does not ask for `ColdCodecs::Smaller` generates exactly what
it did: no public type, generated name, golden or byte on any wire changes.

- **A third cold form.** `ForgeCompileOptions::cold_codecs` takes `ColdCodecs::Smaller` beside `Tables` (still the
  default) and `Printed`. A build that names its hot roots and asks for it has each cold codec generated as a table
  only where a size model finds its table smaller than its printed body in every type and the set's tables save more
  than the walker, and printed with its fields out of line otherwise. Every layout the `Tables` build states is still
  stated, so a codec's types do not depend on the answer. Each cold codec's unit says the answer in one comment line,
  "`{Codec}` by the size model (docs/adr/0203): ...", with each type's bytes as a table and printed and the reason. At
  the stated coefficients every cold codec is printed, so a `Printed` build and a `Smaller` build generate the same
  forms today.
- **The model's answers, per codec.** `HotCodecs::size_of(codec)` and `HotCodecs::sizes()` give each cold codec's
  `sce_build::forge::size_model::CodecSize` (its form, each type's two figures, the reason), which serialises for a
  size ledger to put beside what it reads of the image. A hot codec and one kept printed have none.
- **Refitting the model.** `BodyReadSites::build_lists_sized(hot, printed, &model)` is `build_lists` with the
  coefficients a build hands (`sce_build::forge::size_model::SizeModel`); `build_lists` and `hot_codecs` use
  `SizeModel::THIRTY_TWO_BIT`.
- **Two public fields more.** A Rust crate that builds `BodyReadForms` or `SetCodec` by a struct literal adds
  `BodyReadForms::model_printed` (whether the model prints the codec) and `SetCodec::table_refused` (why no table
  states the codec, as its generation answers, or `None`); one that gives `BodyReadForms` the rest by
  `..Default::default()`, or has them made by `InlineDecode::forms` and `BodyReadSites::of_documents`, changes
  nothing. A match on `ColdCodecs` without a wildcard
  arm adds `Smaller`.

## An algorithm calls the decode and the encode of a codec it imports (ADR 0205, step 1)

Landing: the commit that adds this section. No generated tree, runtime or codec changes.

- **An algorithm may import a codec and call `Frame.decode(b)` and `Frame.encode(f)`**: a decode as the whole
  `init` of a record local of `record:Frame`, an encode as the whole value appended to a byte buffer. The call is
  judged where the document is read, alike on every backend, and every backend and the Interpreter then refuse the
  algorithm by name (`generate/unsupported-feature`) at its first call, since none lowers it yet; Rust lowers it
  in step 2 (docs/adr/0205, D7). A statechart's call of a codec is refused by name where its expression is judged.
- **A new diagnostic code, `algorithm/codec-call-without-may-fail`**: a decode, or an encode of a codec that
  declares `sce:encode-may-fail`, in an algorithm that does not declare `may-fail`. A `match` over
  `DiagnosticCode` names `AlgorithmCodecCallWithoutMayFail`, and a `match` over `ValidationError` names the
  variant of the same name.

## A chain is admitted by a set its reader chooses, and its entries' bodies are read by their codecs (ADR 0199)

Landing: the commits that add ADR 0199. No byte any codec writes or reads changes, and a codec whose document states
none of what follows reads as it read.

- **`ChainHook` gains two provided methods**: `admission(&self, site) -> &'static AdmissionSet`, the set of rules
  the chain `site` is judged by where it states which entries it admits (`AdmissionSet::DOCUMENT` unless the hook
  says otherwise), and `refused(&mut self, site, RefusedEntry)`, the entry the judgement refused, the frame's
  refusal. Both are provided, so a hook written before compiles and reads as it read. `TableHook` gains the same
  two, keyed by the entry's `TableKey`; `ChainHookOf` answers them from the typed hook, and a generated
  `{Codec}TableHook` from the `ChainHook` of each entry type its read reaches, through two hidden methods its
  `{Codec}Hook` trait gains beside `table_admits`, `table_admission` and `table_refused`. Both have bodies, so a
  type is a `{Codec}Hook` exactly where it was.
- **A caller that chooses its rules per read** wraps its hook, `()` among them, in
  `sce_forge_runtime::codec::Admitting::new(&ADMISSION_STRICT, hook)` and reads with it; `Admitting::refusal`
  answers the chain and the entry its admission refused, `RefusedEntry { identity, mandatory, why }`, `why` one of
  `Refusal::UnknownMandatory`, `Reserved`, `Repeated`, `MalformedBody(CodecError)` and `UnreadBody`
  (`#[non_exhaustive]`). The frame's verdict is still `CodecError::ChainEntryRefused`; `CodecError` is unchanged.
- **A document names its sets** (`<sce:admission-set name unknown-mandatory reserved unread-body>`), each a
  `pub static ADMISSION_<NAME>: AdmissionSet` of the codec's module, and may state on a chain a reserved value
  (`reserved-flag`, `reserved-value`), on a known identity a build feature (`feature`, as an arm's, ADR 0072) and
  the codec its body is read by (`body`).
- **`ChainAdmit` gains one word**, `Option<&'static ChainRules>`, and `ChainAdmit::ruled`; `ChainRules` (made by
  `new`, `reserving` and `reading`), `KnownBody` and `BodyRead` are new, and `ChainAdmit::knows` answers whether
  an identity is known in the build. A crate that builds a `ChainAdmit` by
  hand with `ChainAdmit::new` builds it unchanged. `Admits::admits`, a sealed trait's method no crate outside the
  runtime calls, takes the set and the entry's bytes and answers the entry refused.
- **Each chain's site is a public constant of its codec's module**, `{CODEC}_{FIELD}_SITE: ChainSite`, which every
  scan of the chain names: a hook that tells chains apart compares the site it is shown with it, where it spelled
  the codec's and the field's names itself. No `ChainSiteId` is generated (ADR 0199 D6).
- **A chain may place its parts by identity** (`place="by-identity"`, ADR 0199 D7). Its member of the codec's
  parts and the type its `{Codec}Source` accessor returns become `{Codec}{Chain}Placed<'a>`: a `Maybe` of the
  entry's parts for each known identity, named by its `keep`, and `forwarded`, a `Bounded` run of the entries
  forwarded unread (`Bounded::empty()` for none, `(&[entry]).into()` for an array). A sender that staged each
  entry in a slot of its own and copied the slots into a list in wire order fills the places instead,
  `..Default::default()` for the rest; a gated chain is written where a place holds an entry, so the parts hold no
  `Maybe` of the chain. `placed_entries`, `PlacedEntries`, `BoundedIter::present` and
  `Bounded::<FrameSlice<_>, _>::empty` are new in the runtime. A codec with a placed chain is written printed under
  every build of cold codecs. Only a document that states `place` changes.
- **A known identity is the whole identity the wire carries** (ADR 0199, amendment of 2026-12-10): every
  `<sce:known>` states `mandatory="true|false"`, the mark its entries bear, and a document that states none is
  refused (`validation/missing-attribute`), so a document written before states it, read from the upstream
  declaration of the extension it models. An entry whose mandatory flag says otherwise is an entry of an identity
  the chain does not know: refused as `Refusal::UnknownMandatory` where it is marked mandatory and the set refuses
  such an entry, read past otherwise, shown to no participant's hook, kept in no `keep` field and its body not
  read. A `ChainAdmit` built by hand with `ChainAdmit::new` names each known identity whole, its mandatory bit
  among its bits, and an `id` span that holds the mark's; `RefusedEntry::identity` is the identity whole, the mark
  as the entry bore it.
- **A set may read a known identity's body by a codec of its own** (`<sce:admission-set><sce:body chain id
  codec/></sce:admission-set>`, the same amendment). `AdmissionSet` gains `bodies: &'static [SetBody]`, each a
  `SetBody { site, id, codec, read }`, and `AdmissionSet::body_of(site, id)`; a set built by hand adds
  `bodies: &[]`. A set's body read is taken before the document's. `ChainRules::reading(body_at, &[])` rules a
  chain only a set reads a body of. `Admits::admits` takes the chain's `site`.

## A Rust codec's size is found without writing it: `{Codec}Wire::size_of` (ADR 0200)

Landing: the commit that adds this section. No byte any codec writes or reads changes.

- **Every printed Rust positional codec's wire has `size_of(src)`**, public, taking the flag inputs `encode_form`
  takes: the bytes `encode_form` writes for `src`, a `usize` where the encode refuses no value and a
  `Result<usize, CodecError>` with the encode's own refusal where it can refuse one. A consumer that reserved a
  window by `{Codec}Wire::measure(&parts).len()` keeps doing so, and now finds the same number without a write; one
  that wants the number alone calls `size_of`.
- **`count_printed` is gone.** It was hidden from the documentation; a call of `{Codec}Wire::count_printed(src)` is
  `{Codec}Wire::size_of(src)`, with the same type. `count_{arm}` of an arm's entry keeps its name and signature.
- **`SourceWrite` has a provided method `size(src)`**, by default the write run into a `CountSink`, which
  `codec::measure` now asks. A consumer's own impl of `SourceWrite` compiles unchanged, and may answer `size` itself.
- **The runtime gains `codec::vle_width(value, bits)`**, the width of a VLE out of line, which a generated `size_of`
  calls.

## A gated arm's fields may name a build feature: `feature` on a field (ADR 0201)

Landing: the commit that adds this section. No byte a codec without the attribute writes or reads changes, and its
generated Rust is as it was.

- **A Rust crate that compiles a codec whose fields name a feature declares the feature**, on by default as ADR 0072
  asks of an arm's: `[features] default = ["shm"]` and `shm = []` in its `Cargo.toml`. The generated code tests it
  with `#[cfg(feature = "shm")]` and `#[cfg(not(feature = "shm"))]`; a crate that does not declare it gets the
  `unexpected_cfgs` warning, an error under `-D warnings`, and compiles the arm out.
- **A crate whose codecs are compiled by a crate other than the one that declares the feature** forwards it:
  `shm = ["codecs/shm"]`. A `check-cfg` entry (`[lints.rust] unexpected_cfgs = { level = "warn", check-cfg =
  ['cfg(feature, values("shm"))'] }`) silences the warning but declares no feature, so the arm stays out; declare
  the feature instead.
- **In a build without the feature**, the group's enum has the one arm every build keeps, under the name it has in
  every build; `input_<flag>` of the gate answers `false`; and a decode handed the gate set returns
  `CodecError::VariantArmNotBuilt`. A `match` on the group with an arm for each variant puts
  `#[cfg(feature = "shm")]` on the arm of the variant left out.
- **The Rust generator refuses a malformed merge by name** (`generate` fails with a message naming the codec and the
  feature); it is a generator defect, to report, never to work around.
- **Every other backend refuses such a codec by name** (`... names the build feature '<name>' ... has no <Language>
  lowering yet`). A consumer that also generates C, C++, Go, Kotlin, Python or Swift from the same document keeps a
  copy of the document without the attribute for those backends until each follows.

## A peeked variant is read by its dispatch (ADR 0202)

Landing: the commit that adds this section. Nothing a consumer compiles against is renamed or removed, and no byte
any codec reads or writes changes: the decode of every codec is as it was.

- **A codec that is one variant dispatching on a peeked byte, with no field of its own and no input, gains a
  visitor and a dispatch on every backend**: `{Codec}Visitor` and `{Codec}View::dispatch` /
  `dispatch_with` in Rust (views only), `dispatch` of the struct in C++, Kotlin, Python and Swift,
  `Dispatch{Codec}` in Go, and `{codec}_visitor_t` with `{codec}_dispatch` in C11. A consumer that declares a
  name of its own beside the generated module under one of these names renames it.
- **A hand-written dispatch of such a codec goes**: peek the byte, read the arm's body, hand it to the code of that
  arm. Implement the visitor instead, one method per arm (`visit_<arm>`, `Visit<Arm>`, `visit<Arm>`) and
  `other` for the catch-all, and call the dispatch. In Rust, `dispatch_with` takes the chain hook (and the
  admission set it carries) that `read_with` takes.
- **A frame of an arm the build leaves out is handed to `unbuilt(head)`** where the codec has an arm under a build
  feature (Rust, C, C++, Swift). It refuses with `VariantArmNotBuilt`, as the decode does; a consumer that skips
  such a frame answers for it there.
## A host feature a statechart invokes is a call of a standard seam (ADR 0170, amendment of 2026-12-07)

Landing: the commits that add this section. Nothing a consumer compiles today stops compiling and no host feature
changes: `sce-host-mac`, `sce-host-random-bytes`, `sce-host-credential-issue`, `sce-host-credential-revoke`,
`sce-host-cose-verify1` and `sce-host-password-verify` keep their types, records and outcomes
(docs/SCE_HOST_FEATURES.md). What is new is a standard seam for each, whose call is a contracted call the formal judge
reads (ADR 0169 D10) where the host-run `<invoke>` is a premise no seam covers. A `sce-static` statechart generated for
Rust moves one invocation at a time:

- **The import.** `<sce:import kind="seam" src="sce:std/crypto/mac.scxml" as="mac"/>` (or
  `crypto/random_source`, `crypto/cose_verify`, `auth/password`, `auth/credential`), and the enumeration of its
  outcome, `<sce:import kind="enum" src="sce:std/crypto/mac_outcome.scxml" as="mac_outcome"/>`, under any alias the
  statechart likes.
- **The invocation.** `<invoke type="sce-host-mac" sce:request="MacRequest" sce:result="MacResult">` becomes
  `<invoke type="sce:seam" sce:operation="mac.tag">`, its `<param>`s the same names (`key_id`, `message`); the
  `sce:request` and `sce:result` records and their imports go. The operations are `random_source.draw`, `mac.tag`,
  `cose_verify.verify1`, `password.verify`, `credential.issue` and `credential.revoke`, each taking the request's
  fields at their types and bounds (the named bounds `mac_message`, `random_bytes`, `cose_signed` and
  `cose_payload` kept).
- **The completion.** `done.invoke.<id>` carries the record's fields as before, `_event.data.tag`,
  `_event.data.valid` and the rest, except that the text `_event.data.error` is gone: `_event.data.outcome` is a
  value of the feature's outcome enumeration, its success variant for an empty `error` (`drawn`, `tagged`,
  `verified`, `checked`, `done`) and the variant of the same name for each failure or refusal code
  (`invalid_argument`, `unknown_key`, `key_retired`, `busy`, `unavailable`). A guard
  `_event.data.error === ''` is written `_event.data.outcome === mac_outcome.tagged`; a refusal that was
  `error.execution` with `{"reason":"invalid_argument"}` is the outcome `invalid_argument` of the completion. A
  breach of the contract is `error.seam.contract`, which the statechart handles as any call of a seam's.
- **The host.** The machine's `<Machine>Seams` trait gains an accessor per import (`fn mac(&mut self) -> &mut dyn
  MacCalls`), answered with the seam's checked caller (`MacCaller::new(body, world, clock)`) of a body over the
  world the host already has: its world implements `MacWorld` (`key`, and the function `hmac` the key store
  computes), and its body implements `Mac<W>` by asking the world, as `tests/seam_consumer/src/keystore_mac.rs`
  does. The world's `hmac` must answer the same tag for the same key and message, which the contract states and the
  body's proof assumes.
- **Where a seam is no move yet.** `sce-host-mac-verify` and the other host features stay host-run invocations, and
  so does an `sce-host-cose-verify1` that names `sce:payload` (the payload decoded into a record), since the seam
  answers the payload's bytes. A
  statechart that calls one of these seams is generated for Rust, for C11 and for C++, as every statechart that
  imports a seam is (a C11 host answers the seam's checked caller from its table of function pointers, and a C++ host
  a pointer to it from a method of `<Machine>Actions`, docs/SCE_SEAMS.md section 3.5, each over a C11 body of the
  seam's header), and the formal judge's model of a machine refuses the call by name
  until it reads a record, a byte string and a text (ADR 0170, the amendment of 2026-12-07, item 8): the move gives a
  contracted body, a checked caller and a harness now, and a modelled call when the model reads one.
- **A statechart that keeps the host-run invocation** has a model as well (ADR 0170, the amendment of 2026-12-09): the
  formal judge reads each of the six invocations, and `sce-host-password-hash`, as the call of the seam's operation,
  its contract the host's promise and no clause checked at the call, so the move to `sce:seam` is not needed for a
  model. The seam `password` gains the operation `hash` (`password.hash`, answering
  `sce:std/auth/password_hashed.scxml`, the outcome `hashed` for an empty `error`), so a statechart that hashes a
  password moves as the others do. A verification that reads its payload as a record (`sce:payload`) is read too, the
  record its bytes read as chosen among those its exploration names in `<sce:decoded schema="R">` (item 9): an
  exploration of such a statechart adds that element, one `<sce:value>` per record, or the invocation is refused by
  name ("a host-run `<invoke>` that reads a payload as the record `R`, of which the exploration names no record").
  What the move adds is the checked caller, the outcome `error.seam.contract` and a body proved against the contract.
  The refusal of an `<invoke>` the model does not read now names its kind: "an `<invoke>` of a child session or of a
  peer" for a `scxml` or hybrid child and a Mesh request, and "a host-run `<invoke>` of `T`, which the model reads as
  the call of no standard seam: ..." for any other host feature.
- **A Rust crate that builds `sce_build::forge::model::SeamCall` or `sce_build::forge::seam_call::SeamCallInvoke` by
  a literal** names the new fields, `function` (`false` for a call) and `result_fields`; one that reads
  `SeamCallInvoke::result_type` finds `None` for an operation that answers a record and reads `result_fields`.

## A sign-in through an identity provider is a call of the standard seam `identity` (ADR 0212)

Landing: the commits that add this section. Nothing a consumer compiles today changes: the seam, its two records and
its two enumerations are new documents of `sce:std/auth`, no host feature is replaced, and no diagnostic code is
added. A `sce-static` statechart generated for Rust signs a person in through a provider in two calls:

- **The imports.** `<sce:import kind="seam" src="sce:std/auth/identity.scxml" as="identity"/>`, and the two
  enumerations of its outcomes under any alias the statechart likes:
  `sce:std/auth/identity_begin_outcome.scxml` and `sce:std/auth/identity_finish_outcome.scxml`.
- **Begin.** `<invoke type="sce:seam" id="begin" sce:operation="identity.begin">` with the `<param>`s `provider` (the
  id the host's configuration names the provider by, at most 64 bytes), `redirect` (the address the provider sends the
  person back to, at most 2048), `lifetime_s` (how long the flow may live, a `uint32` of seconds from 1 to 3600:
  the document's rule, with no default, and the host keeps the flow no longer), and the two that say what the
  document asks of the authentication, next. `done.invoke.begin` carries
  `_event.data.outcome`, and on `begun` `_event.data.address` (where to send the person, at most 8192 bytes) and
  `_event.data.flow_id` (at most 64). The statechart keeps the flow id and sends the person to the address. It never
  holds the state, the nonce or the PKCE verifier: the host drew them and keeps them under the flow id. The refusals
  are `invalid_argument` (an empty provider or redirect, a redirect the provider's configuration does not admit, a
  lifetime of 0 or above 3600, a context class that is an empty text), `unknown_provider`, `busy` and
  `provider_unreachable`.
- **What the document asks of the authentication** is given at `begin`, by two more `<param>`s every call writes.
  `max_age_s` is an `optional<uint32>`: the oldest authentication the document takes, in seconds; `expr="null"`
  where any age will do, a number or a `uint32` variable where one is asked (`0` asks the provider to authenticate
  the person anew). `acr` is a `list<string[256]>[8]`: the authentication context classes the document takes, any
  one of which will do, in its order of preference; the argument is the name of a list variable of texts
  (`<param name="acr" expr="classes"/>`, a `list<string[64]>[2]` fits), and a list left empty asks for no class.
  The host sends both to the provider and keeps them with the flow; `finish` holds the token to them and answers
  `authentication_unmet` where it fails either. Which class an account counts as a second factor, and how recent a
  sign-in it wants, are rules of its documents; a host's configuration of a provider holds none (ADR 0212, D2 and
  D8), and a flow that asked nothing is refused for nothing of its authentication.
- **Finish.** When the provider sends the person back, `<invoke type="sce:seam" id="finish"
  sce:operation="identity.finish">` with `flow_id` and `callback`, the query or the posted form exactly as it
  arrived at the redirect (bounded by the named bound `identity_callback`, 16384 unless the build gives
  `--limit identity_callback=N`). `done.invoke.finish` carries `_event.data.outcome`; on `verified`,
  `_event.data.issuer` and `_event.data.subject`, which together are who signed in, and `_event.data.email`,
  `_event.data.email_verified`, `_event.data.name`, `_event.data.issued_ms` (milliseconds since
  1970-01-01T00:00:00Z, the form of `utc_ms` of `sce-host-clock-now`) and `_event.data.multi_factor`, whether the
  token records more than one factor: `true` when its `amr` holds `mfa` or methods of two classes of factor, or its
  SAML context class is one of the four ADR 0212, D4 lists, and `false` wherever those tables do not decide it. A
  document that requires a second factor tests it. Two more say what the token records of the authentication, each
  as the token says it and `null` where it does not: `_event.data.auth_time_ms`, an `optional<int64>` in the form
  of `issued_ms`, and `_event.data.acr`, an `optional<string[256]>`, the context class as the provider wrote it. A
  flow that asked a maximum age is verified only with the time present and within that age, and one that asked for
  classes only with one of them in `acr`, so a document that asked reads a present value; one that did not tests
  `!== null` before it reads `.value`. On any refusal every claim is empty, false, zero or absent.
- **The refusals of finish** are fourteen: of the flow (`unknown_flow`, `flow_spent`, `flow_expired`,
  `state_mismatch`), which leave the flow as it was; of the provider's answer (`declined`, `provider_refused`,
  `provider_unreachable`, `malformed`) and of the token (`signature_invalid`, `issuer_mismatch`,
  `audience_mismatch`, `expired`, `nonce_mismatch`, `authentication_unmet`), which spend it.
  `authentication_unmet` is answered only of a flow whose `begin` asked a maximum age or a context class. The ten
  the claim
  named keep their names; `declined`, `provider_refused`, `malformed` and `authentication_unmet` are added (ADR
  0212, D5). A statechart that matches over the outcome matches all fifteen variants; the first, and the value zero,
  is a refusal, and `verified` is the last.
- **`declined` is answered quietly and `provider_refused` is an alarm.** `declined` is the person at the provider:
  they refused, gave up, or could not be signed in without an interaction (`access_denied`, `login_required`,
  `consent_required`, `interaction_required`, `account_selection_required`; in SAML `AuthnFailed`, `RequestDenied`,
  `NoPassive`). `provider_refused` is the provider refusing what the host asked: the request, or the exchange of the
  code (`invalid_grant`, which a PKCE verifier that does not match answers, `invalid_client`, and every code the
  tables of ADR 0212, D5 do not name), and a provider's word that an authentication requirement was not met
  (`unmet_authentication_requirements`, `NoAuthnContext`) of a flow that asked none. A document shows the sign-in
  again for the first and raises the second.
- **What a document decides, and what it does not.** Which provider an account uses, which issuer it trusts, what a
  verified email is worth, what authentication it takes and whether a person is made on first sign-in are the
  document's rules, over the record and over what it gives `begin`. That
  the answer is the provider's, is addressed to this client, is in time and answers this flow is the host's check,
  and the client secret is a host secret no document reads.
- **The host.** The machine's `<Machine>Seams` trait gains `fn identity(&mut self) -> &mut dyn IdentityCalls`,
  answered with `IdentityCaller::new(body, world, clock)`. The world implements `IdentityWorld`, fourteen calls over
  the host's flow store, its provider client and its clock: `may_begin`, `open` and `address` for `begin`; `claim`
  (find the flow, check its age against the lifetime it was opened with and the callback's state, and spend it, in
  one step) and `verify` (redeem the code, judge the token) for `finish`; and `issuer`, `subject`, `email`,
  `email_verified`, `display_name`, `issued_ms`, `multi_factor`, `auth_time_ms` and `context_class`, which the
  body calls only after `verify` answered `verified`. `may_begin` and `open` take the maximum age as an
  `Option<u32>` and the classes as a `&BoundedList<IdentityText256, 8, Inline>`; `may_begin` answers
  `invalid_argument` for a class that is an empty text; `open` keeps both with the flow; `address` writes them into
  the request (`max_age`, `acr_values`); and `verify` holds the token to them: `auth_time` present and no older
  than the age by the host's clock, within the skew, and `acr` one of the classes, byte for byte. `auth_time_ms`
  and `context_class` answer what the token says, `None` where it says nothing. The body implements `Identity<W>`
  by asking the world and decides nothing. The store keeps each flow's lifetime, and what it asked, with the flow,
  as `open` was given them. The contract's other ceilings are 65536 flows held and five minutes of clock skew; the
  host configures less. A host maps each refusal of its provider by the tables of ADR 0212, D5, and reads
  `multi_factor` by the tables of D4. It holds no rule of what an authentication must be: a host that configured a
  required context class or a maximum age for a provider drops it, and the documents ask at `begin`.
- **The claims in a log.** The record's schema marks `subject`, `email` and `name` personal, and the completion of
  the call keeps the marks (ADR 0170, "Amended 2026-12-08: the completion of a call keeps the marks of the record it
  carries"; ADR 0212, D4): `_event.data.subject`, `_event.data.email` and `_event.data.name` are personal values,
  and a `<log>` of one, or of a value computed from one, writes `sce-personal` in its place. The mark is the
  field's: a claim a document copies into a variable of no mark (`<assign location="who"
  expr="_event.data.subject"/>`) is no longer marked there, and a log of that variable writes it in clear, so keep
  a claim you copy out of logs, or hold it in a record whose schema marks the field. The outcome, the issuer, the
  two times, `multi_factor` and `acr` carry no mark and are logged as they are.
- **A worked example** is `tests/seam_consumer`: the statechart `documents/login.scxml`, the body
  `src/host_identity.rs`, which a host may take as it is, and a provider double with a test for each refusal,
  `tests/a_person_signs_in_through_the_standard_identity_seam.rs`. The double stands in for the signature and the
  challenge, so it is a model of what a host's adapter must answer and no test of one.
- **Lanes, and what is not judged yet.** As every statechart that imports a seam, one that calls `identity` is
  generated for Rust, for C11 and for C++ over a C11 body, and the interface of the seam for Rust and C11; the
  worked example below runs on Rust, and no test of this tree generates a C11 or a C++ statechart that calls it.
  The formal judge's model of a machine refuses, by name, a call that takes or answers a value that may be absent
  and one that takes a list (ADR 0170, "Amended 2026-12-08: the model of a call holds what a call carries", item 5,
  and "Amended 2026-12-08: a seam takes a value that may be absent and a list of a count", item 7), so a statechart
  that calls `begin` or `finish` has no model yet, and a flow store several sessions share is a premise of the
  deployment (ADR 0212, D6).
- **SAML 2.0** is a later step under the same two operations, the same records and the same enumerations (ADR 0212,
  order step 4): a statechart written against this section does not change when an account's provider does.

## A value a model drafts is a call of the standard seam `generation` (ADR 0239)

Landing: the commits that add this section. Nothing a consumer compiles today changes: the seam, its record and its
enumeration are new documents of `sce:std/model`, the host feature `sce-host-model-generate` keeps its form, and no
diagnostic code is added. A statechart that drafts with a model moves to the seam where it needs what the feature does
not give: a provider named by id, a record of what left, or a contract the judge replaces by its havoc.

- **The imports.** `<sce:import kind="seam" src="sce:std/model/generation.scxml" as="generation"/>` and the
  enumeration `sce:std/model/generation_outcome.scxml` under any alias.
- **The call.** `<invoke type="sce:seam" id="draft" sce:operation="generation.generate">` with the `<param>`s
  `provider` (the id the host's configuration names the provider by), `instruction` (the document's own text,
  which holds none of the deployment's data), `input` (the text of a value of the input schema), `input_schema`
  and `answer_schema` (the ids of the two schemas), `max_tokens`, `temperature_milli` and `within_ms` (how long
  the document waits: its rule, with no default). Where the invoke of the feature named its answer schema with
  `sce:answer`, the call names its id in `answer_schema`.
- **What leaves** is the input and nothing else: choose its fields by declaring the input schema with them and their
  marks. The host refuses an input that is no value of that schema, and an input schema with a field marked secret,
  as `invalid_argument`, and records the names of the fields of every input it sent.
- **The completion.** `done.invoke.draft` carries `_event.data.outcome`, and on `answered` `_event.data.answer`, a
  text the host found a value of the answer schema; read it into a record with `<sce:lift>` as before, and keep the
  lift's refusal as the document's own. `provider`, `model`, `model_version`, `input_schema` and `sent` are the
  record of the call. A statechart that matches over the outcome matches all nine variants; the first, and the value
  zero, is `invalid_argument`.
- **The host.** `sce-rust-host-features` holds the providers' configuration, the checkers of the schemas by id and
  the call log behind the world calls of the seam; a deployment registers a checker for each schema it names until
  the build writes them (ADR 0239, order step 6), and a provider's protocol adapter is the host's, never the
  application's.
- **Lanes.** As every statechart that imports a seam, one that calls `generation` is generated for Rust, for C11 and
  for C++ over a C11 body, and the interface of the seam for Rust and C11.

## A byte string's run may be one its sender walks: `RunWalk` and `FrameRun::walked` (ADR 0204)

Landing: the commits that add this section. No byte any codec writes or reads changes, and no golden moves. A consumer
regenerates its Rust codecs: a cold printed body writes a byte string by one call, `cold::put_run(w, <value>.inner())`,
where it looped over `ByteRun::slices` around `cold::put_slice`.

- **A sender whose bytes it finds by walking lends the walk**, and lays out no array of slices: it implements
  `sce_forge_runtime::codec::RunWalk` over where the bytes lie and hands `FrameRun::walked(&walk)` where it handed
  `FrameRun::new(&pieces)`. The run may lie in any number of slices.

  ```rust
  use sce_forge_runtime::codec::{Bounded, FrameRun, RunWalk};

  /// A payload in a chain of chunks, walked from its first.
  struct Chained<'t> {
      chunks: &'t Chunks,
      first: ChunkId,
      len: usize,
  }

  impl RunWalk for Chained<'_> {
      fn len(&self) -> usize {
          self.len
      }

      fn each(&self, f: &mut dyn FnMut(&[u8])) {
          let mut at = Some(self.first);
          while let Some(id) = at {
              f(self.chunks.bytes(id));
              at = self.chunks.next(id);
          }
      }
  }

  let chained = Chained { chunks: &chunks, first, len };
  let payload = Bounded::new(FrameRun::walked(&chained)).expect("within the payload's bound");
  ```

  What a walk answers: `len` is the bytes `each` hands, asked once, where `FrameRun::walked` makes the run, which
  keeps the answer (a bound, a length prefix and a size read the run, so `FrameRun::walked` is not `const`); `each`
  hands the slices in order, each once, an empty one adding no byte. The walk is lent for the run's lifetime, nothing
  is boxed, and it is `Sync` (`RunWalk: Sync`), as the bytes a run lends are. A walk whose `len` is not the bytes it
  hands panics when the run is written, naming the run: the length prefix is written before the bytes, so the frame
  would not be the value.
- **An encode calls through the walker in one function**, `sce_forge_runtime::bounded::write_walked::<K>`, out of
  line and one for each sink `K`: it calls the walker's `each` with a closure that writes each slice. A consumer
  that reads the worst-case stack of its images statically states that call to its reader and needs no allowance
  for it: `write_walked::<K>` reaches each `<W as sce_forge_runtime::table::layout::RunWalk>::each` of the image,
  and each of those reaches `write_walked::<K>::{closure#0}`. `scripts/codec_frame_probe.sh` states the two pairs
  for `tools/mcu_stack/worst_case_stack.py` (`--dyn`). A cold body writes a run as a walk of itself
  (`cold::put_run`): there `put_run` asks the run's length through the pointer, and the walk `write_walked` calls
  is `<FrameRun as RunWalk>::each`, which calls on through the walker the run holds, so an image with a cold write
  of a run states those two calls as well.
- **Only an encode reads a walked run.** A decode yields `FrameBytes` as before, and a walked run's length, its
  write, its bound and its comparison are the run laid out's: `FrameRun::len` is the one length of a run in either
  form, and two runs are equal where their bytes are, whatever their forms.
- **What stops compiling, and what to write.**
  - `ByteRun::slices` and its `type Slices` are gone, and so is `RunSlices`: hand a closure to `FrameRun::each`
    or `RunWalk::each`. A run type of the consumer's own that implemented `ByteRun` implements `RunWalk` (`len`
    and `each`) and drops `Slices` and `slices`; `ByteRun` is `Entries + RunWalk + Copy`, and its `write_to` and
    `same_bytes` are provided over the walk.
  - `FrameRun::pieces()` answers `Option<&[FrameBytes]>`: the slices of a run laid out, `None` for a walked run.
  - A `FrameRun`'s entries (`Entries::entries`, `Bounded::iter`) are its bytes by value, `u8`, where they were
    `&u8`: drop a `.copied()`.
  - `FrameRun` is no longer `#[repr(C)]` and is three words, a walked run holding its walker and the length it
    keeps; it stays `Copy`, `Send` and `Sync`, and is no longer `UnwindSafe`. No generated type names its layout
    but through `Layout::new::<FrameRun>()`.

## A host reads a text by the entry point its codec's unit prints (ADR 0208)

Landing: the commits of ADR 0208. The Rust unit of a text codec (`sce:encoding="grammar"`) prints the binder of its
type and `read`, where it printed its plan alone; a statechart's `<sce:lift codec>` reads by the same `read`. Every
name is additive, and no text is read, written or refused otherwise than before.

- **A codec's unit gains four names.** `Value`, the type a text is read into, the codec's `sce:type` as the units of
  its imports declare it (`Value<SceStorage>` where the type holds a text, a byte string or a list, and a caller with
  no allocator names `sce_portable_bytes::Inline`); `Workspace<TABLES>`, what a read takes of its caller beside the
  text; `const fn workspace_bytes(len)`, the `TABLES` a text of at most `len` bytes takes; and `read(text, &mut
  workspace) -> Result<Value, Refusal<'_>>`. A host reads a text of up to 64 bytes with `let mut workspace =
  unit::Workspace::<{ unit::workspace_bytes(64) }>::new();` and `let value: unit::Value<Inline> = unit::read(text,
  &mut workspace)?;`. The read takes no heap, and the unit compiles under `#![no_std]` without `alloc`; the crate asks
  the runtime for `grammar-text` (Rust 1.87), as a machine that lifts by a codec does.
- **A host that wrote its own binder replaces it with the call.** An `impl Bind` written by hand matches on site
  numbers, which are the order the build met each site in: a grammar that gains or moves a field renumbers them, and
  the binder still compiles and writes into other fields. Delete it, with the workspace and step arrays it was called
  with, and call the unit's `read`; the unit's binder is printed from the grammar in the same generation. `PLAN`, the
  `Bind` trait and `grammar::text::read` over slices keep their form, so the old code compiles until it is replaced.
- **A text longer than the workspace serves is refused as `Code::TooLong`** before a byte is read: `bound()` and
  `offset()` are the longest length the tables serve, at least the `len` they were sized for, and the pointer is
  empty. A workspace whose tables hold less than the empty text's does not compile. A codec that tabulates no point
  takes no tables, and `Workspace::<0>` serves every text.
- **The runtime gains `grammar::text::Workspace<TABLES, DEPTH>`, `longest_text` and `read_in`**, which a unit's `read`
  is written over. A host names the unit's alias and not these.
- Regenerate: a machine that lifts by a codec calls the unit's `read` and no longer declares
  `<Machine><Codec>TextBind`, so the codec's unit and the machine are regenerated together (`generate --with-imports`
  writes both). A machine generated before, beside a unit generated after, still compiles: the unit's `PLAN` is
  unchanged.
## A Rust algorithm's failure carries a codec's: `AlgorithmError::Codec` (ADR 0205, step 2)

Landing: the commit that adds this section. No generated tree or codec changes; the Rust runtime
(`sce-forge-runtime`) gains a variant of each of two enums and three items of its `algorithm` module.

- **`AlgorithmError` gains `Codec(CodecError)`**, the failure of a call of a codec an algorithm imports, whose
  contract name is `codec`. The enum is not `#[non_exhaustive]`, so a consumer's `match` over it with no wildcard
  arm stops compiling: add `AlgorithmError::Codec(failure) => ..`, where `failure` is the codec's own
  `CodecError`. The enum stays `Copy`, `Eq` and `Debug`, and no algorithm generated before this landing answers
  the new variant.
- **`CodecError` gains `UnreadBytes`**: a decode handed the whole of a byte string read a frame and left octets
  after it. `CodecError` is `#[non_exhaustive]`, so a consumer's `match` already has a wildcard arm. No generated
  `decode` answers it: a `decode` reads one frame off the front of its cursor and leaves the rest to its caller, as
  before. Only `sce_forge_runtime::algorithm::decode_whole` does.
- **New in `sce_forge_runtime::algorithm`**: `decode_whole(bytes, Frame::decode)`, the value a codec reads from the
  whole of `bytes`; `BufferSink::new(&mut buffer)`, an `SceSink` that appends to an `SceBytes<N, S>` and refuses
  a write past its bound with `CapacityExceeded`; and `append_encoded(&mut buffer, |sink| frame.encode(sink))`,
  which appends the frame of a codec that declares `sce:encode-may-fail` and answers `capacity-exceeded` for the
  buffer's refusal and `codec` for the codec's own. A refused encode leaves in the buffer the octets it wrote
  before the refusal.

## A Rust algorithm lowers a call of a codec it imports (ADR 0205, step 2)

Landing: the commit that adds this section. No generated tree, runtime or codec changes: no committed fixture
calls a codec, and a codec's unit is printed as before.

- **Rust generates an algorithm that calls a codec** (`codegen_matrix::CODEC_CALL_BACKENDS` lists Rust). A decode
  is `let f: Frame = sce_forge_runtime::algorithm::decode_whole(b, Frame::decode)?;`, and an encode
  `f.encode(&mut sce_forge_runtime::algorithm::BufferSink::new(&mut *out))?;` or, of a codec that declares
  `sce:encode-may-fail`, `sce_forge_runtime::algorithm::append_encoded(&mut *out, |sce_sink| f.encode(sce_sink))?;`.
  The unit names the codec's type by the import line every importer of a codec writes, `use super::frame::Frame;`,
  so the codec's unit is a sibling module of the algorithm's, as an imported schema's is. An algorithm that calls a
  codec carries no `#[inline]` hint.
- **A parameter of `record:Frame` is `&Frame`** on Rust: the codec's own type is not `Copy` and a parameter is
  never written. A local is a `Frame` the body owns, and an algorithm that returns the parameter returns a clone
  of it.
- **Which codec's value an algorithm holds**: that of a positional codec whose every field is a number or a
  `bool`, of a fixed size, a `vle` or a `quic-varint`, with no variant, no flag input and no `sce:present-if`.
  An algorithm that names the value of any other codec is refused on Rust by name
  (`generate/unsupported-feature`), with the field that keeps the value out, and so is one that holds the value as
  a part of another (`list<record:Frame>`, `optional<record:Frame>`, a map of it). Before this landing Rust
  refused every algorithm that named `record:Frame`, so no document that generated stops generating.
- **An encode writes a name** (every backend and the Interpreter): the argument of `Frame.encode(v)` is a parameter
  or a local of `record:Frame`, and any other argument is `expression/unsupported-construct` at the argument.
  Before, every backend refused such an algorithm by name, as one whose call it does not lower.
- Every other backend, and the Interpreter, refuse an algorithm that calls a codec, or names its value, by name
  as before.

## A map's type may name the order its keys are walked in (ADR 0207, steps 4 and 5)

Landing: the commits of ADR 0207's order of work, steps 4 and 5, and of step 7 for a Rust and a C11 algorithm; the
commit that adds this section is the C11 runtime's. A machine whose document names no order is as it was: its generated text, the bytes it saves and the order
of its walks do not change.

- **The Rust map takes its order as a type parameter with a default**: `BoundedMap<K, V, N, S, O = PutOrder>`,
  `BoundedSet<K, N, S, O = PutOrder>` and their iterators `Iter` and `SetIter`. A type spelled without the last
  argument is the map of the put order, as before. A consumer's own generic code over a map of any order adds the
  parameter (`impl<K, V, const N: usize, S: MapStorage, O> MyTrait for BoundedMap<K, V, N, S, O>`); where it puts,
  removes or widens it adds the bound `O: MapOrder<K>`, which `put`, `put_found`, `put_slot`, `remove` and
  `widened_map` now carry.
- **An order is a unit type that implements `sce_rust_runtime::MapOrder<K>`**, `fn before(a: &K, b: &K) -> bool`. A
  generated machine declares one per comparison its document names, `<Machine><Alias>Order`, and holds an ordered
  variable in `BoundedMap<K, V, N, SceStorage, <Machine><Alias>Order>`: a host that spells the type of such a
  variable spells the order with it.
- **A Rust algorithm that holds an ordered map is generic over its caller's order** (step 7). A parameter of
  `map<K, V, order:A>` is `&BoundedMap<K, V, N0, S0, O0>` with `O0: sce_portable_bytes::MapOrder<K>`, and the
  destination of such a return `&mut BoundedMap<K, V, B, SR, OR>` with `OR: MapOrder<K>`; a call that lets them be
  inferred from its arguments names neither. The algorithm's unit declares `<Algorithm><Alias>Order` for each order
  its maps name, the type a hand-written caller builds the map it lends in. An algorithm that names no order is
  generated as it was.
- **A C11 algorithm that builds an ordered map declares the map's type in its own header** (step 7): the type of
  step 5, `sce_static_set_<key>_<bound>_by_<comparison>_t` or the map's, and `sce_static_order_<comparison>_<key>`,
  each under the guard a machine's header declares it by, so a program that includes both declares each once. A map
  lent and a destination stay `sce_map_core_t *`. An algorithm that names no order is generated as it was.
- **The Rust saved-state functions of a map take one more type parameter**: `map_to_saved`, `map_from_saved`,
  `map_read_into`, `map_judge`, `set_to_saved`, `set_from_saved`, `set_read_into` and `set_judge` of
  `sce_rust_runtime::saved_state`. A call that lets the arguments be inferred compiles as before; one that names
  them in a turbofish adds the order last (`_` to have it inferred).
- **The C11 `sce_map_layout_t` gains a member at its end**, `sce_map_before_fn before`: the comparison of two keys
  as the map holds them, NULL for a map of the put order. Every layout the header's macros declare sets it. A host
  that writes a layout of its own with a positional initialiser leaves it NULL, the put order, and adds the member
  where its compiler asks for every one.
- **Three C11 macros declare an ordered map**: `SCE_MAP_ORDERED_DECLARE(prefix, K, V, B, FEED, BEFORE)`,
  `SCE_MAP_NESTED_ORDERED_DECLARE(prefix, K, INNER, B, FEED, BEFORE)` and
  `SCE_SET_ORDERED_DECLARE(prefix, K, B, FEED, BEFORE)`. `SCE_MAP_DECLARE`, `SCE_MAP_NESTED_DECLARE` and
  `SCE_SET_DECLARE` keep their parameters and declare what they declared.
- **A fourth declares an ordered map of records that hold maps** (docs/adr/0108, D13 item 2):
  `SCE_MAP_HOLDING_ORDERED_DECLARE(prefix, K, V, B, FEED, START, BEFORE)`, the comparison after the function that
  starts a record's maps. `SCE_MAP_HOLDING_DECLARE` keeps its parameters and declares what it declared. A C11 machine
  whose ordered map holds such a record declares the map's type by it.
- **A C11 machine holds an ordered variable in a type named by its comparison**,
  `sce_static_map_<key>_<value>_<bound>_by_<comparison>_t` and `sce_static_set_<key>_<bound>_by_<comparison>_t`,
  `<comparison>` the function the comparison's own header declares. The machine's header includes that header, which
  until now only its source did, and declares `sce_static_order_<comparison>_<key>`, the function the map calls. A
  host that names the type of such a variable, or its view (`..._view_t`), names it so; a variable of the put order
  keeps its type's name.
- **In an ordered C11 map a slot's `links.prev` is not the entry before it.** Read by slot number, the `prev` fields
  are the sorted positions of the entries; `links.next` is the entry after, as in every map, and is what a host's
  view walks. A host that walked a view backwards through `links.prev` does so only over a map of the put order.
- **`sce_map_assign` takes each entry after the one before it and calls no comparison.** For a map of the put order
  that is what it did. A host that calls it by hand keeps to what the build holds a document to: the two maps are of
  one order.

## A Rust algorithm that returns a text or a byte string is `<symbol>` over `<symbol>_into` (ADR 0210, D8)

Landing: the commits that add this section. One committed unit changes, the golden
`tests/forge/expected/algorithm_cobs_encode.rs`. Nothing a consumer calls is renamed or removed, and what a call
writes is as it was.

- **The generated unit declares a second public function.** A Rust algorithm that returns `bytes[M]` or
  `string[M]` keeps `pub fn f<SceStorage: ListStorage>(args…, out: &mut SceBytes<M, SceStorage>) -> Result<(),
  CapacityExceeded>` (`&mut SceString<M, SceStorage>` for a text), and that function is now one call of
  `pub fn f_into<SceStorage: ListStorage, const SCE_ROOM: usize>(args…, out: &mut Destination<'_, u8, SCE_ROOM,
  SceStorage>)` (`&mut TextDestination<'_, SCE_ROOM, SceStorage>` for a text) over the whole of the caller's
  value, `&mut out.destination()`. The body is in `f_into`. A consumer that declares a name of its own in the
  generated module under `f_into` renames it.
- **A host that wants the value after what a buffer already holds calls `f_into` with the room the buffer has
  left**: `f_into(args, &mut buffer.tail(M))?`, with `buffer` an `SceBytes<N, S>` (or an `SceString<N, S>` for a
  text, or `buffer.text_tail(M)` for a text's UTF-8 bytes after the bytes of a byte string). The value follows
  what the buffer held, and is refused, with what it wrote not to be read, past the smaller of `M` and the room.
  This is what an algorithm's `<sce:append>` of such a call is lowered to.
- **`sce_portable_bytes` gains `Destination` and `TextDestination`**, with `BoundedList::destination`,
  `BoundedList::tail`, `BoundedList::<u8, …>::text_tail`, `SceString::destination` and `SceString::tail`. They
  hold no storage of their own and write through the list's own operations, in `Inline` and in `Heap`, with and
  without the `alloc` feature. A
  consumer type that derefs to an `SceBytes` or an `SceString` and declares a method named `destination`,
  `tail` or `text_tail` keeps calling its own.
- A list an algorithm returns is written as before, into the caller's `&mut BoundedList<T, N, SceStorage>` by one
  function.

## An algorithm appends to a buffer the text or the byte string another algorithm returns (ADR 0210, D2 and D7)

Landing: the commits that add this section. No committed generated tree changes: no committed algorithm calls
another that returns a text or a byte string. No diagnostic code is added.

- **A Rust algorithm may call an algorithm that returns `bytes[M]` or `string[M]`**, as the whole value of an
  append to a buffer it declares: `<sce:append target="out" expr="Callee(a, b)"/>`, a byte string to a byte
  buffer, a text to a text buffer or, as its UTF-8 bytes, to a byte buffer. The call was refused before
  (`expression/unsupported-construct`, "no algorithm's body hands it on Rust yet"). It is lowered to
  `callee::callee_into(a, b, &mut out.tail(M))?;` (`out.text_tail(M)` for a text into a byte buffer): the callee
  writes into the room the buffer has left and no value is held between the two, with and without the `alloc`
  feature. A value past the smaller of `M` and that room fails the calling algorithm with the capacity failure
  it already answers. A generic is called as its instance, at the bound the instance's return evaluates to.
- **A generic over the type of a number may build and return a byte string or a text.** A document that declares
  a type parameter of a numeric class (`<sce:type-param name="W" of="unsigned"/>`) and returns the buffer its
  body builds, `<sce:return expr="out"/>`, was refused where it was read, alone, as an instance and as an import
  (`expression/unsupported-construct`, "a buffer the body is building, used as a value"), and is accepted: the
  judgement at each number of the class read the returned name as a value. Its instance is the unit the same
  body written at the argument generates. No document that was accepted changes.
- **Anywhere else in an algorithm's body such a call is refused, on every backend and in the Interpreter**
  (`expression/unsupported-construct`, "it stands only as the whole value appended to a byte buffer"): an
  operand, an argument, a condition, a local's `init`, the value of an `<sce:assign>` or an `<sce:return>`, the
  element appended to a list and the statement `<sce:call>`. The backends other than Rust
  typed the call as a value wherever an expression stood, and no test ran what they wrote; a document that
  reads such a value moves the read into the callee, or has the host call each algorithm.
- **Every backend but Rust, and the Interpreter, refuse an algorithm that makes the call where it stands**
  (`generate/unsupported-feature`, "does not lower a call of an algorithm that returns a text or a byte string
  yet"), at its first call, naming the callee and the backends that lower one. Each joins
  `codegen_matrix::ALGORITHM_BUFFER_CALL_BACKENDS` in the change that gives it the lowering. Until then a
  document built for one of them keeps such a call out of an algorithm's body.
- **A Rust document that is no algorithm** (a transform, a condition, a validator) is refused such a call as
  before, in new words: "returns string[M], which it writes into a destination its caller holds: on Rust an
  algorithm's body alone hands it one". A Rust statechart's `<assign>` of such a call is unchanged (ADR 0184, D1).
- A byte string a call returns appended to a text buffer is `algorithm/append-type-mismatch`, a call with
  other than its callee's count of arguments `algorithm/call-arg-count-mismatch`, and a call of a callee that
  declares `may-fail` from a body that does not is refused at the call, each as it is for any other call.

## A generic walks the fields of the record it is given: `<sce:fields>` and `<sce:build>` (ADR 0209, step 4)

Landing: the commit that adds this section. No document written before it is read otherwise and no unit generated
from one changes: the statements are new, and only a generic that holds one is read by them.

- **A generic over a `product` record is instantiated as any generic is**: an `<sce:import>` passes it the record
  (`<sce:type-arg name="R" type="record:Payload"/>`), and `generate --with-imports` generates the instance as a unit
  of its own, named for the generic and its arguments. What the unit computes is fixed by the record's schema: its
  fields in the order the schema declares them, each by the arm its type has.
- **A field added to, removed from or moved in the schema changes what the instance computes**, with no edit of the
  generic or of the import. A consumer whose bytes are a contract with another build regenerates both sides from the
  one schema.
- **A record one of whose fields no arm takes is refused where the instance is made**
  (`type-param/field-shape-unmatched`, naming the field, its type and the patterns the arms take). Add the arm to
  the generic, or give it a record whose fields its arms take; the generic is not at fault, and the code is not
  `type-param/instance-breaks-its-generic`.
- **The lanes are the base language's.** An instance is ordinary statements, and each backend lowers it or refuses it
  as it does the same statements written by hand. A record that holds a list is an algorithm's parameter on Rust
  alone (SCE_FORGE.md §4.12), so a generic instantiated at such a record generates on Rust and is refused by name on
  every other backend.
- **An arm's import of its own generic passes names alone** (`type="$E"`, `bound="$N"`). One that passes a type or
  a bound built from them is refused where an instance is made (`validation/attribute-rule-violated`), as is an arm
  whose import reaches its generic again through another document, and an instance that would import itself
  (`validation/cross-kind-circular-dependency`).
- **`type-param/field-shape-unmatched` is a new diagnostic code**, the catalogue's 689th. A consumer that matches
  over every code adds it.

## A generic that returns its parameter's type declares a class that is no list and no byte string (ADR 0166, D4)

Landing: the commit that adds this section. No committed document is read otherwise and no committed generated tree
changes: no committed generic returns its type parameter's type without one of the three classes. No diagnostic code
is added.

- **A generic algorithm whose signature returns `$T` declares `fixed`, `entry` or `key` of `T`**, or a class that
  implies one of them (`scalar`, `record`, `product`, a numeric class). One that declares none is refused where it is
  read (`type-param/class-not-held`, at the first `<sce:return>` of its body, naming the three). Before, such a
  generic was accepted, and its instance at a list or a byte string was refused where it was made
  (`type-param/instance-breaks-its-generic`): an algorithm returns either only as the buffer its body builds
  (SCE_FORGE.md §4.12), and a body builds none of `$T`. Add the class. A generic that returned an optional or a map
  of `$T` whole, from a call or from a map's value, has no class to declare yet: write the document at each type.
## An engine's clock counts microseconds, and a delay is due at its own (ADR 0134, amended 2026-12-08)

Landing: the commits that add this section. This is a change of the statechart runtimes and of the code a machine
is generated as, not of a codec: a consumer that generates only codecs changes nothing. A consumer that generates
a machine regenerates it at this pin, as at every pin: a machine and the runtime it calls are one pin, and what a
generated machine calls of the scheduler's clock changed its name with its unit.

- **What a machine does differently.** A `<send>` whose delay is not a whole number of milliseconds is due at its
  own microsecond after the turn that sent it, where it waited to the next whole millisecond: `delay="0.3ms"` is
  due 300 microseconds on, and was due a millisecond on. A delay of whole milliseconds is due when it was.
- **A host that drives its engine in milliseconds changes nothing.** Each runtime keeps its millisecond calls with
  the meaning they had, derived from the microsecond ones: the move (`advance_time_ms`, `AdvanceTimeMs`,
  `advanceTimeMs`, Python's `advance_time`, C11's `<m>_advance_time_ms`), the reading (`now_ms`, `NowMs`,
  `nowMs`), rounded down, and the wait until the next deadline (`time_until_next_scheduled_ms`,
  `timeUntilNextScheduledMs`, C++'s `timeUntilNextScheduled()`), rounded up. A host that needs the finer unit
  calls the same names ending `_us`, `Us`.
- **A host that gives its engine a clock of its own gives it microseconds, and the name says so.** What stops
  compiling, and what to write:

  | Runtime | Was | Is |
  |---|---|---|
  | Rust | `SceClock::Source(read)`, `read` answering milliseconds | `SceClock::SourceUs(read)`, answering microseconds |
  | Go | `SceClock.ElapsedMs()`, `ManualClock.Advance(ms)` | `ElapsedUs()`, `AdvanceUs(us)` |
  | Kotlin | `SceClock.elapsedMs()`, `ManualClock.advance(ms)` | `elapsedUs()`, `advanceUs(us)` |
  | Swift | `SceClock.elapsedMs()`, `ManualClock(startMs:)`, `advance(_:)` | `elapsedUs()`, `ManualClock(startUs:)`, `advanceUs(_:)` |
  | C11 | `sce_clock_source(read, user)`, `sce_clock_read_fn` | `sce_clock_source_us(read_us, user)`, `sce_clock_read_us_fn` |
  | C++ | `ISceClock::elapsedMs()`, `ManualClock::advance(ms)` | `elapsedUs()`, `advanceUs(us)` |

  A host whose source counts milliseconds multiplies its reading by a thousand where it answers; a deadline between
  two of its steps is then reached at the later one, never before.
- **The origin of a manual clock is a count of microseconds under the spelling it had.** `SceClock::Manual(n)`
  in Rust, `NewManualClock(n)` in Go, `ManualClock(n)` in Kotlin and C++ and `sce_clock_manual(n)` in C11 compile
  unchanged and read `n` as microseconds. An origin of zero, which is what a test and a replay start at, is the
  same instant; a host that starts a clock at a wall-clock millisecond multiplies it by a thousand, or its `now_ms`
  reads a thousandth of what it set. No deadline moves either way: each is a sum from a reading.
- **A bare-metal Rust HAL compiles unchanged.** `Hal::now_ticks_ms` is still the one reading a HAL must answer;
  `Hal::now_ticks_us` is provided from it, a thousand microseconds a millisecond. A HAL with a finer tick source
  overrides `now_ticks_us`, and a delay below a millisecond is then due at its microsecond on the target too.
- **A C11 image links the seam it linked.** `_sce_clock_now_ms` is still the link-time clock, read as a thousand
  microseconds a millisecond. An instance that has a finer source takes it with `sce_clock_source_us`.
- **A saved state is the format it was.** A delayed send's `due` is a wall-clock millisecond: the wait left is
  rounded up to the next whole millisecond where it is saved and is a thousand microseconds each where it is
  restored, so a restored send is never due before its delay.
- **Code that reads a scheduler's storage directly** meets its fields and calls under their unit
  (`fireTimeUs`, `readyAtUs`, `NextReadyAtUs`, `peek_next_due_us`, Rust's `helpers::send::delay_ticks_us`),
  and the instants it passes
  (`PopReadyEventAt(now)`, `popReadyEvent(now)`, `drain_due(now)`) are microseconds: pass the engine's
  `now_us`.
- **A Kotlin consumer of `:sce-kotlin-scenarios`** passes `advanceUs = { us -> sm.advanceTimeUs(us) }` where it
  passed `advance = { ms -> sm.advanceTimeMs(ms) }`: the replay hands a step's wait in microseconds, whichever of
  `advance_ms` and `advance_us` states it (`backends/kotlin/scenarios/README.md`).

## A byte string an algorithm returns without `may-fail` answers no failure, and `may-fail` keeps what is proven

Landing: the commits that add this section. The generated trees of `sce:std/hash/sha256`, the goldens of the
algorithms that return a byte string, and the goldens and trees of every `may-fail` algorithm whose body holds an
operation the interval analysis proves change. A consumer regenerates its forge code.

- **A Rust algorithm that returns `bytes[N]` and declares no `may-fail` returns `()`**, where it returned
  `Result<(), CapacityExceeded>`: the build proves every append of its body within the `N` bytes, and the
  function reads what its body answers over the whole destination through
  `sce_forge_runtime::algorithm::proven::appended`, which stops only where the proof is broken.
  `sce:std/hash/sha256` is one. A call that hands on or unwraps the old `Result` (`sha256(&data, &mut out)?`,
  `.expect(..)`) no longer compiles; call it as a statement, `sha256(&data, &mut out);`.
- **Its body, `f_into` (ADR 0210, D8), still answers `Result<(), CapacityExceeded>`.** The proof is of the whole
  `N` bytes, and `f_into` writes the room its caller hands it, which may be less: a host that calls
  `f_into(args, &mut buffer.tail(N))` reads the answer, the capacity failure of that room. Only `f`, over the
  whole destination, answers nothing.
- **A call appended whole counts as the bound its callee states.** In a body that declares no `may-fail`,
  `<sce:append target="out" expr="Callee(a)"/>` adds at most the `M` of the callee's `bytes[M]` or `string[M]`,
  and `Codec.encode(v)` at most the codec's most encoded bytes, whatever the call writes: three calls of a callee
  that returns `bytes[8]` are proven in a buffer of 24 bytes and refused in one of 10
  (`algorithm/append-past-capacity`). Widen the buffer and the return to the sum of the bounds, or declare
  `may-fail`, where a call past the room left answers `capacity-exceeded` when it runs. The encode of a codec
  with no most encoded bytes is proven nowhere and needs `may-fail`.
- **A C11 one returns `void`**, where it returned `bool`; a call tested in an `if` no longer compiles, so call it
  as a statement. The branch past the capacity is `SCE_UNREACHED()`, and the file includes `sce/portability.h`.
- **Such a document with an append the build cannot prove within its bound is refused**
  (`algorithm/append-past-capacity`, naming the appended value, the buffer and the length it can reach): guard the
  append by the buffer's length, or by a counter that moves with it, or declare `may-fail`, whose append answers
  `capacity-exceeded`. A walk (`<sce:foreach>`) adds at most its source's length times what one round appends.
  A Rust crate that matches on `DiagnosticCode` with no wildcard arm meets `AlgorithmAppendPastCapacity`.
- **A `may-fail` algorithm checks only the operations the analysis cannot prove.** An integer operation, an index
  read, a narrowing store or a shift's count it proves is written as it is in a body that declares no `may-fail`:
  Rust through `sce_forge_runtime::algorithm::proven`, every other backend as its operator, its index or its
  conversion. No signature changes and no value changes, since a proven operation never fails; the generated text
  of a `may-fail` body does, and a crate that compiles it already depends on the forge runtime.

## A link whose stream cannot lose its boundary writes no path for a lost one (ADR 0111, amendment of 2026-12-07)

Landing: the commits that add this section. No byte any link reads or writes changes; what a link generates for a
refusal that cannot happen is gone, and a slot too short for a header no longer loses the stream.

- **`<Link>Refusal::closes` (C11 `<link>_refusal_t.closes`) is generated only where a header can be refused**: a
  stream framed by its framer's header whose framer can refuse a header alone (a closed enum in it), or whose length
  counts the whole frame (`length-counts="frame"`). A datagram link, a link framed by a prefix of its own, and a link
  whose header nothing refuses under `length-counts="following"` have no such field; it was always false there, so a
  consumer that read it drops the read.
- **`is_lost` (C11 `<link>_link_is_lost`) is generated only where a header can be refused**, for the same links. A
  consumer that asked it of any other link drops the call: such a stream never loses where its frames start.
- **A pump handed a slot shorter than the framer's header refuses it as `oversize`**, at offset 0 and with no framer
  value, and reads nothing of the stream, which keeps where its frames start for the next pump. It used to lose the
  stream and refuse it as one that closes the instance.
- **The stream reader gains a form for each framing.** `sce_link_runtime::stream::Deframe` keeps `feed` and adds
  `feed_whole` (no header can be refused: whole and oversize frames alone), `feed_judged` (a framer's refusal of a
  header is handed on with the header) and `feed_unjudged` (no framer judgment); C11's `sce_link_deframe_feed`
  takes a NULL `header_ok` for no judgment. A consumer that calls `feed` itself changes nothing.

## A generated Rust unit names no feature of the crate that includes it (ADR 0053, amendment of 2026-12-07)

Landing: the commit that adds this section. A generated codec wrote `#[cfg(feature = "alloc")]` and a generated
bounded collection `#[cfg(feature = "std")]`, each read against the features of the crate that includes the unit, so
a consumer that declared neither met `unexpected_cfgs` (an error under `-D warnings`) and a consumer that declared
one carried a feature only for generated code. The runtime now answers both by its own `alloc`, where it is built.

- **A consumer declares nothing for `alloc` or `std`.** Delete `alloc = [...]` and `std = []` where they existed only
  for generated code, with their entries in `default`. Where such a feature also forwarded to
  `sce-forge-runtime/alloc`, ask for it on the dependency instead:
  `sce-forge-runtime = { ..., features = ["alloc"] }`.
- **`encode_to_vec` exists exactly where `sce-forge-runtime` is built with `alloc`**, which Cargo turns on for the
  runtime once any crate of the build asks for it. A unit declares the facade, and its `Vec` and `VecSink`
  imports, inside `sce_forge_runtime::with_alloc! { ... }`, which gives back its items with the runtime's `alloc`
  and nothing without it; the vector is `sce_forge_runtime::__private::Vec`, so the unit writes no
  `extern crate alloc`. A bare-metal crate that leaves `alloc` off sees the sink-based `encode` alone, as before.
- **A bounded collection holds its slots in `sce_forge_runtime::slots::Slots<T, CAPACITY>`**: on the heap where the
  runtime is built with `alloc`, in the value where it is not. It was the heap where the consumer declared and set
  `std`, the value elsewhere; a crate whose build asks for the runtime's `alloc` while it set no `std` now holds its
  slots on the heap. The collection's API, its `CAPACITY` and its handles are unchanged.
- **`sce-rust-mesh` has no `alloc` feature.** It asks for the runtime's `alloc` itself; a crate that wrote
  `features = ["alloc", ...]` on it drops `"alloc"`.

## A generated Rust unit names no crate but its runtime (ADR 0053, amendment of 2026-12-07)

Landing: the commit that adds this section. A forge unit named `sce_portable_bytes` (an algorithm's bytes, text and
list types, an enum's or a record's `MapKey`, a pool's `SlotIndex`), `sce_rust_regexp` (a regular-language test or a
normal form) and `critical_section` (a `shared` pool without 64-bit atomics) by their own names, so a crate that
included one declared each, and a crate that declared `sce-forge-runtime` alone met `E0432` and `E0433`.

- **A crate that includes forge units depends on `sce-forge-runtime` alone.** Delete `sce-portable-bytes` where it was
  declared only for generated code; keep it where your own code names its types, or name them through
  `sce_forge_runtime::portable`, which is the same crate. This replaces "A Rust record or enum unit is a key of a
  map, and a crate that compiles one names `sce-portable-bytes`" and the buffer pool's "the crate that compiles it
  depends on `sce-portable-bytes` directly" above.
- **A unit or machine that tests or normalises a text asks for the runtime's feature `regexp`**:
  `sce-forge-runtime = { ..., features = ["regexp"] }` where it declared `sce-rust-regexp`, which it then deletes.
  `grammar-text` turns `regexp` on. The feature needs Rust 1.87, as the crate did.
- **A `shared` buffer pool on a target without 64-bit atomics asks for the runtime's feature `critical-section`**
  where it declared the `critical-section` crate, and keeps the target's implementation of the section.
- **A machine crate that includes a forge unit**, a schema unit it holds or an algorithm it calls, depends on
  `sce-forge-runtime` beside `sce-rust-runtime`; a machine names its own bounded types through
  `sce_rust_runtime::portable` as before. The types are one type whichever path names them.
- **`sce-rust-runtime`, `sce-rust-lua` and `sce-link-runtime` declare Rust 1.85**, the forge runtime's number:
  the runtime and the link runtime hold generated units (the engine's error reasons, the link's seams), which name
  `sce-forge-runtime`, so both depend on it, the runtime with no feature in every profile. A crate built with an
  older Rust moves to 1.85. `record-cbor` still asks for `std` and now turns on the forge runtime's `alloc`
  rather than the dependency, which the runtime has in every build; the entry above that calls the feature
  optional because of the forge runtime's newer Rust no longer holds.

## A build runs a document's test vectors as tests of its unit (ADR 0111, amendment of 2026-12-07)

Landing: the commit that adds this section. A crate that generated a codec or an algorithm through
`sce-codegen-build` got no tests from the `<sce:test-vector>` rows its documents state: the include form left each
unit's tests out.

- **Ask for them on the build: `Generation::new().documents([...]).with_imports().test_vectors()`.** The run writes
  `<unit>_test.rs` beside each unit whose document states rows, and `write_module_declarations` declares it
  `#[cfg(test)] mod <unit>_test;` beside `pub mod <unit>;`. The crate's `cargo test` runs one `#[test]` per row, named
  `test_vector_<unit>_l<line>` by the line of the row in its document; no other build compiles them. Nothing else in
  the crate changes: the tests need no feature, no allocator and no dependency but `sce-forge-runtime`.
- **A crate that declares its modules by hand** from `sce-codegen generate --emit include --test-vectors` includes
  `<unit>_test.include.rs` beside `<unit>.include.rs`, in the same module. `--test-vectors` without
  `--emit include` is refused as `cli/usage`: the module form writes the tests always.
- **Which rows a Rust build runs.** An algorithm's, of every parameter and return type a row can write (a number, a
  `bool`, a text or a byte string), and a plain codec's. A codec of a variant, a TLV chain, flag inputs, a repeat or
  a `present-if` field that states rows is refused by `generate` as before (`generate/unsupported-feature`).
## A C11 link that blocks answers whether its consumer took each event (ADR 0111, D2)

Landing: the commit that adds this section. A link whose `<sce:backpressure>` is `drop` or `signal-event` keeps the
receive path it had, in both lanes, and so does the Rust link of any policy. What changes is the C11 header of a link
that declares `block` and at least one `<sce:inbound>` row, which until now was written as a link that drops, and
the post of a C11 machine that imports one.

- **`<link>_inject_fn` returns `bool`.** It answers whether the consumer took the event: `true` for an event it took,
  and for one it will never take; `false` where it has no room, at which the receive path stops. A consumer that posts
  into a generated machine returns `<machine>_post_<link>(...) != SCE_LINK_POST_FULL`.
- **`<link>_deliver` takes two more arguments and returns `bool`**: `size_t *done`, how many events and refusals of
  the frame were handed on already (0 before a frame's first delivery, counted on by the call), and
  `size_t *injected`, which the call adds the events it injected to. It returns whether the frame was delivered to its
  end; a caller that gets `false` delivers the same bytes again later with the same `done`.
- **A pump may return with a frame held**, which `<link>_link_is_blocked` and
  `<link>_established_session_is_blocked` answer. The next pump hands on the event that stopped the last one before
  it gives the driver its tick or asks it for a frame, so a host pumps a link that holds a frame again once its
  consumer has room, whether or not the driver has more. A stream link's `slot` is lent to that pump as the last one
  left it. `<link>_link_t` and `<link>_established_session_t` hold what the path keeps, which their `_init` builds.
- **`<machine>_post_<link>` counts no refused post for a link that blocks.** It answers `SCE_LINK_POST_FULL` as
  before, where the inbox has no room or the latch of the instance holds a refusal, and
  `<machine>_refused_inbox_posts` no longer counts that answer for such a link: the link keeps the event.
- **`sce/forge/link_stream.h` gains `sce_link_deframe_step`**, which reads a piece up to the first frame it hands on
  and returns how many bytes it read. `sce_link_deframe_feed` reads a whole piece as it did.

## A link that signals its backpressure names the event it signals by (ADR 0111, D2)

Landing: the commit that adds this section. It changes which link documents are read; no generated file differs.

- **A link whose `<sce:backpressure>` is `signal-event` and which declares an `<sce:inbound>` row writes
  `event="E"` on that element**, the event that tells a machine how many events of an instance its inbox had no room
  for. Such a link without it is refused with `validation/missing-attribute`; until now it was read, and written as a
  link that drops. A link that means to drop says `drop`.
- **`event` is refused anywhere else**: with the policy `drop` or `block`, and on a link that declares no row
  (`validation/attribute-rule-violated`). A link with no row and `signal-event` is read as before.
- **The event is one nothing else of the link names**: not a row's event, nor the one `<sce:opened>`, `<sce:closed>`
  or `<sce:refused>` names (`validation/duplicate-id`).
- **A Rust crate that builds `sce_build`'s `LinkInstances` field by field names one more field**,
  `backpressure_event`; one that builds it from `Default::default()` is unchanged. The page of a link (`pseudo`) has a
  line `backpressure-event <e>` for it, and `apis/forge-ast.v1.schema.json` the property.

## A C11 machine is told how many events a link that signals lost (ADR 0111, D2)

Landing: the commit that adds this section. A machine that imports no link whose `<sce:backpressure>` is
`signal-event` with an `event` is generated as before, in every lane. What changes is the machine that imports one.

- **The event the link names is an event of the machine**, typed by a record the build derives, `<Event>Row`: `link`,
  the handle of the instance, and `lost`, a `uint32`. The machine imports `sce:std/link/backpressure.scxml` whether
  its text does or not; a document that already holds a record under the derived name, or whose other link's table
  posts the event, is refused (`validation/duplicate-id`).
- **`<machine>_post_<link>` of a C11 machine counts a lost event in a tally, not in `<machine>_refused_inbox_posts`.**
  It answers `SCE_LINK_POST_FULL` as before where the inbox has no room or the latch of the instance holds a refusal,
  and now also while the machine has not been told of a run of events of that instance. A host that read
  `<machine>_refused_inbox_posts` to learn of lost events of such a link reads the machine's event instead; the
  counter still counts an event of an instance whose entry was opened for another since.
- **The machine posts the event itself**, at the end of the drain that made room, so a host calls no function for
  it and finds none: the event has no `_raise_` entry and no lend. The first lost event of a run calls the waker
  installed with `<machine>_inbox_wake_with`, as a post the inbox took does.
- **The C11 machine holds `sce_link_tally_t <link>_tallies[capacity]`** in `<machine>_link_tallies_t`, beside its
  inbox, and includes `sce/link_latch.h`, which gains the tally: `sce_link_tally_count`, `sce_link_tally_follow`,
  `sce_link_tally_pending`, `sce_link_tally_take` and `sce_link_tally_open`. Its size grows by four bytes for each
  entry of the link's table.
- **The C11 and Rust headers of the link itself do not change**: a link that signals is pumped as one that drops.
- **A Rust machine holds the event's type and is never told it**, since the inbox its coupling posts into takes every
  event. A Rust crate that builds `sce_build`'s `LinkKind` field by field names one more field,
  `backpressure_event`, and `apis/forge-ast.v1.schema.json` has the property.

## The engine vocabulary names what a send over a link failed by (ADR 0111, D3)

Landing: the commit that adds this section. `stdlib/engine/error_reason.scxml` gains four communication codes, so
every runtime tree generated from it is regenerated (`regen-runtime-rust`, `-cpp`, `-c`, `-go`, `-kotlin`, `-python`,
`-swift`), and so is every committed tree whose source hash covers the standard library.

- **The `ErrorReason` of every engine has four members more**: `staleLink` (112), `poolExhausted` (113), `pastLimit`
  (114) and `encodeRefused` (115), each a communication code named as the outcome of `sce:std/link/tx_outcome.scxml`
  it is. A `match` or `switch` over the vocabulary that must be exhaustive names them.
- **The communication half is numbered in two runs.** 66 onward stay the rows of SCE_MESH.md section 16.7, in its
  order, and 112 onward are what a `<send type="sce:link">` failed by, so a row added to either takes the next number
  of its own run. The C++ `kReasonCodeTable` holds the Mesh rows alone, as before.
- **No engine raises one of the four until a machine sends over a link**, which the sections below describe.

## A statechart sends over a link by `<send type="sce:link">` (ADR 0111, D3)

Landing: the commit that adds this section. No generated tree changes: no committed document writes the statement
but `tests/forge/conformance/link_events/link_events_speaker.scxml`, which no lane generates yet.

- **A `<send>` of the type `sce:link` is read as a statement of its own**, under `datamodel="sce-static"`: the build
  holds it as the action `sce_link_send`, with `event`, `targetexpr`, `id` and its `<param>`s. Before, it was read as
  a `<send>` whose type was the text `sce:link`. A tool that walks the forge AST meets one more value of an action's
  `type`.
- **Every lane refuses a document that writes it**, as `generate/unsupported-feature`, by the statement's name, until
  the Rust and C11 lanes lower it.
- **A Rust crate that builds `sce_build`'s `LinkKind` or `Action` field by field names one more field** each,
  `transmit` and `link_send`. Neither is serialized, so `apis/forge-ast.v1.schema.json` is unchanged.
- **The removed attributes of a `<send>`** (`sce:qos`, `sce:pattern`, `sce:reply-event`, `sce:reply-timeout`,
  `sce:deadline`, `sce:priority`) are refused on this statement as on every other send.

## A link names the listeners its host accepts instances on: `<sce:listeners>` (ADR 0111, D1)

Landing: the commit that adds this section. No generated tree changes: no committed document that a lane generates
names a listener. A link that declares no `<sce:listeners>` is read, typed and generated as before.

- **A link may hold `<sce:listeners>`**, one `<sce:listener name="N"/>` for each endpoint its host accepts instances
  on. A link that holds it names `<sce:opened>` too. The names are refused where the link is read if there is none or
  more than 256, if one is no ASCII letter followed by letters, digits and underscores
  (`validation/attribute-rule-violated`), or if one is given twice or spelled by a backend as another is
  (`validation/duplicate-id`).
- **The `opened` event of such a link carries a record the build derives**, `<Event>Row`: the fields of
  `sce:std/link/opened.scxml` and, after them, `listener`, a value of an enum the machine holds as `<Alias>Listener`.
  A dial's `done.invoke.<id>` carries the standard record, as before. A document that already holds a record or an
  enum under a derived name, or whose imported event schema types the event, is refused (`validation/duplicate-id`).
- **Every lane refuses a document that imports such a link**, as `generate/unsupported-feature`, by the link's name,
  until the Rust and C11 lanes take the listener at the host's open (the next section).
- **A Rust crate that builds `sce_build`'s `LinkInstances` or `LinkKind` field by field names one more field** each,
  `listeners`; one that builds either from `Default::default()` is unchanged. `apis/forge-ast.v1.schema.json` has the
  property on both, and the page of a link (`pseudo`) a line `listener <name>` for each.
- **`schemas/sce-forge-ext.xsd` declares `<sce:listeners>` and `<sce:listener>`.**

## The host's open of an instance names the listener it came in on (ADR 0111, D1)

Landing: the commit that adds this section. Every committed Rust tree whose machine imports a link is regenerated:
each link type gains one `impl`. No committed C11 tree changes: no committed machine imports a link that names its
listeners.

- **A Rust link type is `Unlistened` or `Listened`** (`sce_rust_runtime::link_table`), and the generated machine
  declares which. `Engine::open_link::<K>` now asks `K: Unlistened`, so a host of a link that names no listener
  compiles as before against a regenerated machine, and a machine generated before this commit does not compile
  against the new runtime until it is regenerated.
- **A Rust host of a link that names its listeners calls `Engine::accept_link::<K>(instance, listener)`**, where
  `listener` is a value of `K::Listener`, the machine's own enum `<Machine><Alias>ListenerEnum`, which a transition
  reads `_event.data.listener` in. `open_link::<K>` does not compile for such a link.
- **A C11 host of such a link passes the listener to `<machine>_open_link_<alias>`**, between `opened` and `handle`,
  as a value of `listener_of_<link>_enum_t`, which the machine's header declares with a constant for each name
  (`LISTENER_OF_<LINK>_<NAME>`). A value the link names no listener by answers `SCE_LINK_STALE` and mints nothing.
  The open of a link that names none is declared as before.
- **The record the open posts** is the record `opened` and, after its fields, `"listener":"<name>"`, the name the
  link declares. `sce/link_table.h` gains `sce_link_accepted_json`, `sce_link_put_opened` and
  `SCE_LINK_LISTENER_ROOM`, and `sce_rust_runtime::link_table` gains `accepted_json`; `sce_link_opened_json` and
  `opened_json` write what they wrote.
- **The slot of a C11 machine's `_event.data` holds that record** whether or not a transition takes the event, so
  `<MACHINE>_DATA_LEN_DECLARED` of a machine that imports such a link counts it.
- **Every other lane refuses the import of a link**, as before.

## The host's accept of an instance is a step of its own in a run's trace (ADR 0111, D1)

Landing: the commit that adds this section. No generated tree changes. The states `docs/formal/models.json` records
of `LinkChannel.cfg` and `LinkChannel_two.cfg` change, since both now hold with listeners.

- **An observer that matches `sce_contract_observer::LinkOp` exhaustively gains an arm**: `LinkOp::HostAccept
  { slot, generation, listener }`, told for `Engine::accept_link`. `LinkOp::HostOpen` is told for `open_link` alone,
  as before. `LinkOp::listener()` gives the name.
- **The run trace format gains the op `host-accept`**, which says `table`, `handle` and `listener`, the name the
  link declares. Its version stays 3: no run written before changes, and a reader built before this refuses a run
  that holds the op as one it does not know. `sce_build::run_trace::LinkOp` gains `HostAccept` and `listener()`.
- **A traces manifest gives the listeners of a link table's link**: `links[].listeners`, an object from the table's
  alias to the names in the order the link declares them. A run with a `host-accept` of a table the declaration
  gives no listener, or with a `host-open` of a table it gives some, is refused at that step.
- **A model of the link's shape a repository judges its own runs against** defines `HostAccept(i, l)` and gives
  `P`, its listeners, in the configuration it names: the trace module names the action, and the judge replaces
  `P`. `docs/formal/LinkChannel.tla` takes two more constants, `P` and `DialNamesNone`.

## A deployment binds each listener of a link to its endpoint: `listeners` (ADR 0111, D1)

Landing: the commit that adds this section. No generated tree changes: nothing a backend writes reads a
deployment's endpoints.

- **A link's entry in a deployment writes `bind` or `listeners`**, exactly one: `bind`, the one endpoint of a
  link that names no listener, or `listeners`, a mapping from each name the link's document declares
  (`<sce:listener name="N"/>`) to its endpoint, written as `bind` writes one. A deployment of a link that names no
  listener is read as it was.
- **A link that names its listeners is no longer bound by `bind`.** Its entry writes `listeners` with an endpoint
  for each name, and one that still writes `bind` is refused as `deploy/link-listener-not-bound`, at the first
  name the link declares. This reaches a deployment only once its link's document gains `<sce:listeners>`.
- **An entry with no `bind` is refused by another code.** It was `mesh/deploy-parse`, serde's refusal of the
  missing key; it is `deploy/link-endpoint-not-exactly-one`, with the two keys in `expected`, and stands on the
  link's key. An entry that writes both keys is the same code, with `listeners` as `actual`.
- **Three codes are added to the diagnostic schema's `code` enum**: `deploy/link-endpoint-not-exactly-one`,
  `deploy/link-listener-not-bound` and `deploy/link-listener-not-declared`, each of the stage `mesh-deploy`.
  The last carries `replace_one_of` over the names the link declares, and no fix for a link that declares none.
- **A caller of `sce_build::mesh::deploy`**: `LinkConfig::bind` is `Option<String>` (it was `String`; read it
  with `as_deref()`), `LinkConfig::listeners` is the mapping, and `validate_link_listeners_cross_doc` holds a
  deployment's names to its link documents, as `validate_link_driver_class_consistency` holds its drivers.
  `DeployError` gains `LinkEndpointNotExactlyOne`, `LinkListenerNotBound` and `LinkListenerNotDeclared`, so a
  match of it that names every variant gains three arms.

## The Rust machine sends over a link, through a sender its host registers (ADR 0111, D3)

Landing: the commit that adds this section. No committed tree changes: this repository commits no generated Rust link
that declares an `<sce:outbound>` row, and no machine sends over a link but
`tests/forge/conformance/link_events/link_events_speaker.scxml`, which the conformance crate generates as it builds.
A consumer's Rust link that declares such a row gains a type alias when it is generated again.

- **A generated Rust link with an outbound row gains `pub type <Link>Sent`**: its `<Link>Outbound`, at `'static`
  where the enum borrows. Nothing else of the link changes; `send` still takes `&<Link>Outbound`.
- **A Rust machine that writes `<send type="sce:link">` is generated**, where it was refused as
  `generate/unsupported-feature`. Its type of each link it sends over, `<Machine>Link<Alias>`, implements
  `sce_rust_runtime::link_table::LinkSends`, with `Sent = <Link>Sent` and `Refused = <Link>SendError`, and the
  machine names the link's module, and the module of each codec a sent row encodes by, as siblings
  (`super::<document>`), as its receive coupling does.
- **The host registers a sender for each such link**: `engine.register_link_sender::<<Machine>Link<Alias>>(sender)`,
  `sender` an `FnMut(SlotIndex, &<Link>Sent) -> Result<(), <Link>SendError> + Send + 'static` that hands the value
  to the `send` of the instance the handle names. A machine whose host registers none raises `error.execution`
  (`processorUnregistered`) at each send, where its document names the event.
- **The sender is called inside the macrostep**, so it does not wait. Under the drive the macrostep runs inside the
  pump's call of the instance the event came from; a host that holds that instance for the call cannot hand it a
  frame there, and answers `<Link>SendError::Link(LinkError::Backpressure)` or posts the row's event
  (`<Machine>Post`) so the send runs at the engine's next step.
- **`sce_rust_runtime::link_table` gains** `LinkSends`, `LinkSender`, `LinkSendFailure`,
  `EngineState::register_link_sender` and `EngineState::send_link`. A send is no step of the link's table, so the
  run trace and `sce_contract_observer::LinkOp` are as they were.
- **A Rust crate that calls `sce_build::forge::link_dial::table_context`** passes one more argument, the name of
  the types of a link's module, and `LinkKindContext` gains `sends`.
- **The C11 lane lowers the statement too**, in the section "The C11 machine sends over a link, through a sender its
  host registers" below.

## A C11 machine is lent a row's byte string as a view (ADR 0111, D2)

Landing: the commit that adds this section. No committed tree changes: this repository commits no generated C11
machine that imports a link. What changes is a C11 machine generated from a document that imports a link whose row
carries a byte string as a field of its own; every other machine is generated as before, in every lane.

- **The field is a `sce_forge_bytes_view_t` in the record of the row's event**, `<machine>_<event>_payload_t`, where
  it was the buffer of its bound, `sce_static_bytes_<N>_t`. Both have the members `data` and `len`, so code that reads
  `.data[i]` and `.len` compiles as it did; code that names the type, takes `sizeof` of the field or of the record,
  or copies the record to keep it, changes. The record no longer grows with the bound.
- **Under `<machine>_receive_<link>` the view is of the bytes the link's pump decoded**, read in place, and nothing
  is copied. It is good until that call returns: a host action handed the bytes copies what it keeps before it
  returns, and the statechart keeps them by assigning them to a variable.
- **`<machine>_post_<link>` keeps such a row in the inbox's slot as the record's JSON**, in every build, and the
  machine reads the byte string into a member of its own, `lifted_<event>_<field>`, where it takes the event. The
  machine grows by one buffer of the bound for each such field. A row with no such field is posted as before.
- **A text, and a byte string inside a record, a list or an optional value a row carries, are copied as before.**
- **`<MACHINE>_DATA_LEN` is as it was**: sized for the JSON of every row's record, a byte string at up to six bytes
  of text for each of its own.

## The encoded length of a body is held to the body's largest frame (ADR 0065 §6 R9)

Landing: the commit that adds this section. No byte any codec writes or reads changes, and no diagnostic code is
added.

- **A field an `<sce:embed sce:length-from>` names no longer makes its codec one that may fail where it holds the
  body's largest frame.** The largest frame is the body's codec's fields at their full width, a gated one as if it
  were there, the widest arm of a variant, each byte string, text and list at its bound, and each codec it holds in
  turn. A one-byte length before a body of at most 255 bytes refuses nothing, and its generated encode writes the
  length with no check.
- **A document that declared `sce:encode-may-fail="true"` for such a length alone is refused**
  (`codec/encode-may-fail-without-refusal`). Drop the declaration, and remove the `?` or `.expect(..)` at the
  codec's `encode_to_vec` call sites, as the first section says; a codec that holds it and declared for it alone is
  named the same way.
- **A length its body may be past is refused as before where the document declares nothing**
  (`codec/undeclared-encode-refusal`), and the message now says why: the number of bytes the body may encode to
  ("the body it counts encodes to as many as 256 bytes"), or the field of the body that states no bound ("field
  'rest' (sce:bit-size="tail") has no sce:max-size"). State the bound on that field, widen the length, or keep the
  declaration.
- Of SCE's own documents none changes its declaration. The conformance fixture `codec_encoded_length_checked` holds
  its length in one byte where it held it in two, so that a body past the field is one a case reaches.

## A codec's stated largest frame is the size no frame of it is past (ADR 0205, "Decided while building", 3)

Landing: the commit that adds this section. No byte any codec writes or reads changes, and no diagnostic code is
added. Regenerate every codec.

- **What was wrong.** The number a generated codec stated as its largest frame, Rust's and C++'s
  `MAX_ENCODED_BYTES`, C11's `<CODEC>_MAX_BYTES` and the reserve of a Go `EncodeToBytes`, came from a count of its
  own, and that count was below a frame the encode writes for two shapes of document:
  - a codec with a `<sce:variant>` that also holds a `<sce:embed>`, a `<sce:repeat>` or a `<sce:tlv-chain>`: the
    count was the fixed bytes and the widest arm, with the list and the embedded body left out
    (`codec_quic_varint_positions` stated 132 and writes up to 142);
  - a codec written field by field (one with a `vle`, a `quic-varint`, a list, an embedded body, a gated field or a
    field after its payload) whose fixed fields reach fewer bytes by their `sce:byte`s than they take when written
    one after the other: a `vle` of a `uint32` at `sce:byte` 0 before two `uint64` at 1 and 2 stated 15 and writes
    up to 21.

  A buffer of the stated size refused such a frame: `CodecError::BufferOverflow` from a Rust `SliceSink`,
  `SCE_FORGE_CODEC_BUFFER_OVERFLOW` from a C11 `<codec>_encode_to_buf`. No backend wrote past the buffer: every sink
  checks its room before it writes.
- **The stated number is now the codec's largest frame**, the one size the build bounds a codec by
  (`codec_size`): each field at its full width, a gated one as if it were there, each byte string, text and list at
  what the node's storing form holds of it (its bound, or in a C11 tree the deployment's capacity), each codec it
  holds in turn, and the widest arm of a variant after all of them. No value encodes to more.
- **A constant that grows.** A codec of the first shape, and a codec that holds one. A buffer declared
  `[u8; Codec::MAX_ENCODED_BYTES]` or `uint8_t buf[CODEC_MAX_BYTES]` grows with it and needs no edit; a number
  copied from the old constant is too small.
- **A constant that shrinks.** A codec written field by field whose `sce:byte`s counted bytes it never writes: the
  old count ended the fixed fields at the largest `sce:byte` plus its width, and the encode writes each field at its
  own width (`codec_fixed_after_lengthref`: 1508 to 1507; `codec_ext_timestamp`: 27 to 26). The smaller number
  holds every frame.
- **A constant that is gone.** A codec with no largest frame states none. Rust, C++ and Go already stated none for a
  codec whose own field nothing bounds; now a codec that holds such a codec states none either (the old count left
  the body out and stated a number), and so does a codec generated with none of its imports read
  (`compile_forge_from_string` and `compile_forge_with_deploy` read one document, so a document that holds another
  has no size there). C11 defined `<CODEC>_MAX_BYTES` as
  18446744073709551615 for a codec with no largest frame, and now defines no macro. A site that names a constant
  that is gone stops compiling: size the buffer from the value (`{Codec}Wire::size_of`, ADR 0200) or from your
  transport's frame size, or state the bound the document leaves out (`sce:max-size`, `max-count`, `max-depth`).
- **A C11 tree counts a codec under an import at the deployment's capacity** (ADR 0077 §7), as it counted the
  import itself: `<CODEC>_MAX_BYTES` of a codec that holds, through another, a byte string the deployment gives 8
  bytes counts 8 for it where it counted the protocol's bound, and has a number where the protocol states no bound.
- **A link.** A link with an `<sce:outbound>` row and no `<sce:tx-pool>` encodes into a buffer of its codec's
  largest frame. That buffer grows or shrinks with the constant, and a link whose codec has no largest frame is
  refused when it is generated (`generate/invalid-config`: "the codec '...' its outbound event '...' is encoded by
  has no largest frame (...), and the link names no <sce:tx-pool>"); the old count gave it a buffer some frames did
  not fit. Bound the codec, or name a transmit pool, whose slot holds the frame.
  `link/pool-slot-smaller-than-framer-max` compares a pool's slot with the same size, so a framer of the first
  shape needs the larger slot the message names, and a framer with no largest frame is refused where the old count
  had left its bodies out.
- **Kotlin, Python and Swift** state no such constant and are unchanged, as are the `<NAME>_MAX_BYTES` of a C11
  CBOR or content-line codec, which were this size already.
- **`sce-build` as a library.** `ImportContext::codec_max_bytes` and `codec_max_received_bytes` are
  `codec_largest_written_bytes` and `codec_largest_received_bytes`, each an
  `Option<Result<u64, codec_size::Unbounded>>` that carries why a codec has no largest frame.
  `CodecModel::max_frame_bytes`, `max_frame_bytes_as`, `frame_bytes_with` and `frame_bytes_with_as` are removed:
  `codec_size::largest_frame_bytes` answers the size for a reading (`codec_size::Measure::LANGUAGE`, `WRITTEN`,
  `RECEIVED`), and `largest_frame_bytes_with` for a model whose imports are already measured.

## A Rust statechart holds a variable under `v_`, and a host reads it by the name it had (ADR 0213)

Landing: the commit that adds this section, and the one after it for the last two items. Every generated Rust
machine that declares a `datamodel="sce-static"` variable changes text; a consumer that commits a generated machine
generates it again. No diagnostic code is added.

- **A host changes nothing for a document that compiled.** `policy.<name>()`, `snapshot().data.<name>`,
  `<Machine>InvokeParams.<name>`, `<Machine>Deployment.<name>` and the keys of a saved state keep the author's name
  in snake_case, and the shape of a saved state does not change. What moved is the policy's private field,
  `v_<name>`, which no host could reach.
- **A variable may be named as the policy names a field or a parameter of its constructor** (`session_id`,
  `script_engine`, `pending_invokes`, `sce_inputs`). Before, the generated machine did not compile (E0124, a field
  declared twice) though `sce-codegen check` passed the document. A consumer that renamed a variable to get past
  that may name it back.
- **A published variable named as a function of the policy, or beginning `sce_`, has no `policy.<name>()`**
  (`new`, `build`, `actions`, `default`, `initial_state`, `event_id`;
  `sce_build::reader_names::rust_policy_methods()` is the whole set, read from the templates). Before, the machine
  did not compile, or the reader stood in front of the runtime's function of that name. Read the variable from
  `snapshot().data.<name>`.
- **A published variable spelled as the member another variable is held in has no reader on Kotlin, Swift, Python
  and C++**: `v_<name>` on C++ and Python, `v<Name>` and `v_<name>` (which folds to it) on Kotlin and Swift.
  Beside a variable `<name>` the Kotlin and Swift machines did not compile and the Python reader answered with the
  other variable; C++ withheld it already. Read it from the snapshot's data, or name the variable otherwise. Rust,
  Go and C11 write the reader as before.
- **The Rust policy has no field `child_session_id`.** It was written where a parent built a child and read
  nowhere, and it stood in the names the policy builds for its invokes (`child_<invoke id>`), so an
  `<invoke id="session_id">` did not compile. A child's session id is its policy's `session_id`.

## Two names of one kind differ in snake_case, camelCase and PascalCase (ADR 0213, D9)

Landing: the commit that adds this section. No committed document is read otherwise and no committed generated tree
changes: over the 2,344 tracked `.scxml` documents the rule refuses none.

- **`validation/folded-code-identifier` is a new diagnostic code**, the catalogue's 690th. A consumer that matches
  on `code` exhaustively adds an arm. Its stage is `validation`, its spec anchor `SCE Accepted Subset §2.14.2`, its
  `actual` the later declaration as the document spells it, and its `fix` a `rename_duplicate` whose `what` is the
  kind of name (`variable`, `host action`, `argument`, `import alias`, `enum variant`) and whose `id` is that
  declaration.
- **A statechart under `datamodel="sce-static"` that declares two variables a fold spells alike is refused where
  it is read**, by `check`, `check --lint` and every `--language` alike: `countMax` beside `count_max`
  (`count_max` in snake_case), `count__max` beside `count_max` (`countMax` in camelCase), `_count` beside `count`
  (`Count` in PascalCase). Before, `check` passed it and the generated machine declared one member twice, or, in
  Python, held the two variables in one attribute. Rename one of the two.
- **So is one that declares a variable a fold leaves no name of**: `_`, `__`, and `_1x`, which is `1x` in
  camelCase. A name begins with a letter once its leading underscores are dropped.
- **The same holds for the host actions of one statechart that imports no seam, for the arguments of one
  `<sce:action>`, and for the aliases of one document's imports** (a statechart's or a forge document's).
  `doIt` beside `do_it` was one method of the host interface declared twice on Rust, Python and C11, and two
  methods of one name on C++, Kotlin and Swift. One action named at several calls is one name, as before.
- **So are two variants of one enum**, whichever `<data>` holds each: `dot` beside `Dot`, `two_part` beside
  `twoPart`. Before, `check` passed the enum, its unit declared one enumerator twice on every backend whose
  convention joined the two, and a union over it was refused at generation, backend by backend
  (`generate/unsupported-feature`, "the cases `dot` and `Dot` are both the Kotlin class `Dot`" and its like).
  Those texts are no longer written: the refusal is this code, placed on the later variant in the enum's
  document, for every backend. An exact duplicate stays `validation/enum-variant-duplicate-name`.
- **Two names of two kinds are not compared**, and a `<data id>` under `ecmascript` or `null` is not asked:
  it is the script engine's name.
## The C11 machine sends over a link, through a sender its host registers (ADR 0111, D3)

Landing: the commit that adds this section. No committed tree changes: this repository commits no generated C11 link
that declares an `<sce:outbound>` row, and no generated C11 machine that imports a link. A consumer's C11 link that
declares such a row gains declarations when it is generated again and loses none.

- **A generated C11 link with an outbound row gains** `<link>_outbound_t`, an enumerator
  `<LINK>_OUTBOUND_<EVENT>` for each row; `<link>_sent_t`, the event with a union of one `const <codec>_t *` for each
  row, `value.ev_<event>`; and `<link>_link_send(self, sent)`, which calls the row's own
  `<link>_link_send_<event>`. A link that declares `<link>_established_session_t` gains
  `<link>_established_session_send` the same way, and `<link>_over.h` of a link that sends through a pool gains
  `<link>_link_over_send(self, pool, sent)`. Every send of a row keeps its name and its parameters. A value whose
  event names no row sends nothing and is answered with `link_status == SCE_FORGE_LINK_ERR_DRIVER`.
- **A C11 machine that writes `<send type="sce:link">` is generated**, where it was refused as
  `generate/unsupported-feature`. Its header includes the header of each link it sends over, by the sibling
  convention (`#include "<link>.h"`), and `<machine>_links_t` gains a sender and its `user_data` for each.
- **The host registers a sender for each such link**, once the machine is initialised and again after a restore:

  ```c
  static <link>_send_result_t send(void *user_data, sce_slot_index_t instance, const <link>_sent_t *sent) {
      return <link>_link_send(the_instance(user_data, instance), sent);
  }

  <machine>_register_link_sender_<alias>(&sm, send, instances);
  ```

  A machine whose host registers none raises `error.execution` (`ERROR_REASON_PROCESSOR_UNREGISTERED`) at each send,
  where its document names the event. A registration replaces the one before it, and `NULL` registers none.
- **The sender calls the link's send in the host's translation unit.** A pool over the pool header's own storage is
  `static`, one in each translation unit that includes the header, so the machine's source includes the link's
  header for its types and calls no send of it.
- **The sender is called inside the step the statement runs in**, so it does not wait. Under
  `<machine>_receive_<link>` that step runs inside the pump's call; a host whose driver cannot be asked to send inside
  its own receive answers `SCE_FORGE_LINK_ERR_BACKPRESSURE`, or posts the row's event (`<machine>_post_<link>`) so the
  send runs at the machine's next step.
- **What a failed send raises**, each `error.communication` under the id the statement writes: a handle the machine's
  table no longer holds, `ERROR_REASON_STALE_LINK`, for which the sender is not called; `pool_exhausted`,
  `ERROR_REASON_POOL_EXHAUSTED`; a codec status other than `SCE_FORGE_CODEC_OK`, `ERROR_REASON_ENCODE_REFUSED`;
  `SCE_FORGE_LINK_ERR_BACKPRESSURE`, `ERROR_REASON_BACKPRESSURE_DROP`; any other status of the driver,
  `ERROR_REASON_SEND_FAILED`. No answer of a C11 driver raises `ERROR_REASON_PAST_LIMIT`.
- **A Rust crate that calls `sce_build::forge::link_send`** finds `rows_sent_over`, `c11_senders`,
  `C11LinkSender` and `C11LinkSentRow` added; `kinds_sent_over` answers what it did.

## A C11 machine's slot of `_event.data` holds a link's rows in the builds that write their text (ADR 0086, section 8)

Landing: the commit that adds this section. No committed tree changes: this repository commits no generated C11
machine that imports a link, and a machine that imports none is generated as before. What changes is the header of a
C11 machine that imports a link whose rows, refusals or signal carry a record larger than anything else the machine
holds as text.

- **`<MACHINE>_DATA_LEN` is smaller in a build that writes none of that text.** A machine built with no inbox
  (`SCE_MAX_INBOX` 0, the default) and no trace port (`<MACHINE>_TRACE_PORT` 0, the default) is only driven: each
  record is lent to the call that processes its event, no JSON of it is written, and the slot counts none. Every
  queue entry, the event being processed and the scratch shrink with it. A row that carries a byte string of
  262140 bytes cost about 1.5 MB in each; it costs nothing there now.
- **A build with an inbox counts the rows a post keeps as text**: those whose record holds a byte string lent
  (`sce_forge_bytes_view_t`). A row with none is kept in the inbox's slot as its record and is not counted.
- **A build with the trace port counts every row, refusal and signal**, as before.
- **`<MACHINE>_DATA_LEN_DECLARED` is defined under `#if` where those builds differ**, on `<MACHINE>_TRACE_PORT`
  and `SCE_MAX_INBOX`, and is one `#define` where they do not. Code that reads the macro reads the number of its
  own build. Every translation unit that includes the machine's header is compiled with the same two settings, as
  it already had to be.
- **A host that hands the machine a row's event as JSON through `<machine>_raise_external`** is no producer the
  slot is sized for: the link's coupling is. Such data is kept where it fits the slot and refused whole past it,
  counted by `<machine>_refused_event_data` and raised as `error.execution` where the document names it, as any
  data past the slot is. Hand the frame to the link, or the row to `<machine>_receive_<link>` or
  `<machine>_post_<link>`.
- **The header's comment says, for each input, the builds that count it.**
- **A Rust crate that calls `sce_build::forge::generator::c11_data_slot`** finds `C11DataInput::written`
  (`C11DataWritten`) and `C11DataSlot::posted` and `traced` added; `declared` is the slot of a build with no inbox
  and no trace port. An event a link's coupling raises answers its link's arrival where it answered
  `C11DataArrival::Transition` once a transition took it.

## A C11 machine's trace port writes the text of a link's event from its record (ADR 0086, section 8, item 8)

Landing: the commit that adds this section. No committed tree changes: this repository commits no generated C11
machine that imports a link, and a machine that imports none is generated as before. What changes is a C11 machine
that imports a link and whose own readers read an event's typed data (no script engine, no autoforwarded child).

- **`<MACHINE>_DATA_LEN` no longer depends on the trace port.** An event a link's coupling raises (a row's, the
  event its refusals are posted as, the event it signals its backpressure by) is held by a queue entry and an inbox
  slot as its record, and no JSON of it is written beside the record for the run trace. A build with the trace port
  has the slot of the same build without it. The section before this one said such a build "counts every row,
  refusal and signal"; it counts none now.
- **`<MACHINE>_DATA_LEN_DECLARED` is chosen on `SCE_MAX_INBOX` alone**, in a machine with a row whose record lends a
  byte string (`sce_forge_bytes_view_t`), which a post still keeps as the record's JSON. Any other machine's header
  defines it once.
- **`<MACHINE>_TRACE_DATA_LEN` is new**, in the header of a machine whose run trace says the data of an event its
  coupling raises: the bytes of one buffer the machine holds in a build with its trace port, `trace_data`, as large
  as the longest of those texts with its NUL. `sizeof(<machine>_t)` of such a build grows by it and shrinks by what
  each queue entry, inbox slot and scratch buffer lost.
- **`<machine>_trace_step` is told the same step.** `step->data` of a step that takes such an event is the text it
  was, written from the record as the step is opened, and valid until the hook returns, as every text of a step is.
- **`evt->data` of such an event is empty in every build**, but for a posted row whose record lends a byte string.
  A host that reads it in `<machine>_external_enqueue` (`<MACHINE>_INBOX_PORT`) read the record's JSON in a build
  with the trace port and the empty text in one without; it reads the empty text in both. The record is
  `evt->payload`, under its tag.
- **A save writes such an entry with no data in every build**, as a build without the trace port did.
- **A Rust crate that calls `sce_build::forge::generator::c11_data_slot`** finds `C11DataWritten::Traced` gone and
  `C11DataWritten::Never` in its place, `C11DataSlot::traced` gone and `C11DataSlot::trace_data` added, and
  `C11DataInput::said` added. One that calls `sce_build::forge::link_coupling::c11_coupling` finds
  `C11Coupling::traced` (`C11CouplingTraced`) and `C11CouplingRow::name` added.

## A save leaves out an event a link raised that the machine has not taken (ADR 0086, section 8, item 8)

Landing: the commit that adds this section. The committed Rust trees of machines that import a link whose rows
raise events gain one function of the policy (`queued_link_row`) when they are generated again; this repository
commits no generated C11 machine that imports a link. A machine that imports no link is generated as before, and
saves the text it saved.

- **`external` of a saved state holds no event the coupling of a link raised.** A row's event, the event a link's
  refusals are posted as and, in C11, the event a link signals its backpressure by are held by the queue as their
  record, which names the instance it came from by a handle. A restore closes every instance the save held open
  (ADR 0111, D1) and an event of an instance its link's table no longer holds is discarded where it is taken (D2),
  so a restored machine could only discard such an event. The Rust and the C11 save step over an entry that holds
  such a record. Before, each wrote the entry with its name and the text the entry held, which was none in Rust and
  in C11 for a row that lends nothing: a restored machine met an event of that name with no data.
- **The format is the one it was.** `external` is the same array of the same members, shorter by those entries; no
  format number moves and no schema changes. A state an earlier build saved with such an entry is read as before.
- **Every other queued event is saved as it was**, one under the name of a link's event that holds no record
  included: a text a host or a peer handed the machine under that name is written with its data.
- **Nothing is lost that a restore kept.** The machine that saved still holds the entry and takes it at its next
  step. An event still in the inbox at a save was never part of a saved state, and is not now.
- **A Rust crate that implements `EventQueueStorage`** for a queue of its own adds `payloads`, the payload each
  queued event carries, front first, as it has `persons`; one that wraps an `EventQueue` hands on
  `EventQueue::payloads`.
- **`StatePolicy::queued_link_row` is new**, and defaults to none: the instance a queued payload's row came from,
  read in place. The generated machine answers it from `link_row`. A machine generated before this commit and built
  against this runtime answers the default, and saves the entry as it did.

## A C11 post keeps a row's lent byte string as its bytes (ADR 0086, section 8, item 8)

Landing: the commit that adds this section. No committed tree changes: this repository commits no generated C11
machine that imports a link, and a machine that imports none is generated as before. What changes is a C11 machine
that imports a link whose row carries a byte string as a field of its own, and whose own readers read an event's
typed data (no script engine, no autoforwarded child).

- **`<machine>_post_<link>` keeps such a row as its record, with the bytes beside it.** The inbox's slot and the
  queue's entry hold the record under its tag, and in `data` the bytes of each byte string the record lends, end to
  end in the order the record declares them, with a NUL after them. No JSON of the row is written. The sections "A
  C11 machine is lent a row's byte string as a view" and "A C11 machine's trace port writes the text of a link's
  event from its record" said a post keeps the record's JSON; it keeps the bytes now.
- **`<MACHINE>_DATA_LEN` of a build with an inbox counts those bytes, not their text**: the sum of the bounds of the
  byte strings the record lends, and one, where it counted the record's JSON at up to six bytes for each. A row whose
  body is a byte string of 262140 bytes costs 262141 bytes in each queue entry, inbox slot and scratch buffer of such
  a build, where it cost about 1.5 MB. Where that sum is no more than the machine holds anyway, the header defines
  `<MACHINE>_DATA_LEN_DECLARED` once, and a build with no inbox is as it was.
- **The statechart reads the same record.** `_event.data.<field>` of a posted row is the view it was, aimed at the
  bytes the machine holds for the event it is processing, and good until the machine takes its next external event.
  A byte string that holds a zero byte is taken whole.
- **`evt->data` of such an event is bytes, not a text**, where a host reads it in `<machine>_external_enqueue`
  (`<MACHINE>_INBOX_PORT`): as many as the record's views count (`evt->payload.as.<event>.<field>.len`), each
  view's `data` NULL until the machine takes the event. A hook that reads `evt->data` of every event as a text
  ending in a NUL must not for these.
- **A host that hands the machine such an event through `<machine>_raise_external` with a payload under the row's
  tag** is no producer of it: the entry is kept only where each count is within its field's bound and `data` names
  the bytes, and is refused as data past the slot is otherwise. Hand the row to `<machine>_post_<link>`.
- **`lifted_<event>_<field>` is still a member of the machine**, which a delivery that carries the record as text
  under the event's name is read into.
- **A machine whose own readers read the text of every event is as it was**: its post keeps the record's JSON.
- **A Rust crate that calls `sce_build::forge::generator::c11_data_slot`** finds `C11DataInput::lent_max_len`
  added, which `C11DataSlot::posted` counts where it counted `data_max_len`. One that calls
  `sce_build::forge::link_coupling::c11_coupling` finds `C11CouplingRow::lends` gone, `lent` (`C11LentBytes`) and
  `lent_max_len` in its place, and `C11Coupling::kept` (`C11CouplingKept`) added.

## A machine refuses a delivery named as a link's event that carries no record (ADR 0086, section 8, item 8)

Landing: the commit that adds this section. The committed Rust trees of machines that import a link whose rows
raise events change one arm of `lift_event_payload` for each such event when they are generated again; this
repository commits no generated C11 machine that imports a link. A machine that imports no link is generated as
before. What changes is a machine whose own readers read an event's typed data (no script engine, no autoforwarded
child) and that imports a link whose coupling raises events: a row's event, the event its refusals are posted as,
the event it signals its backpressure by.

- **Text under such an event's name is refused, in Rust and in C11.** A host that raised the event by name with its
  record as JSON (`Engine::raise_external_by_name`, `<machine>_raise_external`), or a parent or a peer that sent
  it, had the record lifted out of the text and the event taken. The machine refuses the delivery whole now, at the
  door every delivery meets (ADR 0086, section 4.2): `error.execution` is taken in its place where the document
  declares a transition on it, and where it declares none nothing is, the delivery counted as a discarded external
  event. The reason is one sentence in both lanes, behind the event's name: "the event is its link's to raise, and
  this delivery carries no record of its link". Hand the frame to the link, or the row to the coupling
  (`receive_<link>` and `post_<link>` in Rust, `<machine>_receive_<link>` and `<machine>_post_<link>` in C11).
- **So is an event of that name with no data**: one a save an earlier build wrote held, which a restore queues with
  no record, and one whose lend ended before the machine's turn reached it (ADR 0124, D5). Each was refused before
  too, in the words of a reader that found no JSON; the reason is this sentence now.
- **`lifted_<event>_<field>` is no member of the C11 machine**, and `<machine>_lift_<event>` is not written for
  such an event: nothing is read through them. The section before this one said the member stayed; it goes with
  the lift.
- **The longest reason the C11 machine raises may change**: the reasons of the lift it no longer has are not
  counted and this one is, and `<MACHINE>_DATA_LEN` moves with it where a reason was the longest thing the slot
  held.
- **A machine whose own readers read the text of every event is as it was**, in both lanes: the C11 coupling of
  such a machine posts a row whose record lends a byte string as its text, so text under the name is read there.
- **A Rust machine built without `std`** has no door that refuses, and takes such a delivery as one that carries
  no data, as it takes any delivery whose typed payload did not ride with it.
- **A Rust crate that calls `sce_build::forge::c11_reasons`** finds the row `lift_no_record` (`LIFT_NO_RECORD`)
  added. `sce_build::forge::link_coupling::NO_RECORD_OF_ITS_LINK` is the sentence, and `door_lifts` says which
  events a door lifts.
## A codec states the one value every frame holds in an element: `fixed` and `sce:fixed` (ADR 0100 §3)

Landing: the commits before the one that adds this section. No document that fixes no value changes: its model, its
`--emit-ast`, its generated code and its bytes are as they were, and no diagnostic code is added.

- **`fixed="0x1D"` on an `<sce:flag>`, `sce:fixed="0x1D"` on a `<data>` or an `<sce:field>`** of an unsigned integer
  or an enum whose `sce:bit-size` is a number of bits or `vle` (SCE_FORGE.md §4.6) states the one value every frame
  holds in the element. The forge AST carries it as `fixed`, an integer, on the field or the flag, absent when the
  attribute is.
- **The element is no member of the value.** A field fixed whole has no member in the value, its builder, its view,
  its owned mirror, its parts or its source. A fixed flag has no accessor and no setter; its carrier stays a member,
  and the encode writes the fixed bits from the document whatever the member holds there. A default instance holds the
  fixed bits of a carrier. A document that moves a constant from `value=` to `fixed` drops the reads and writes of
  that flag from its callers: a site that names the accessor stops compiling.
- **A decode refuses a frame that holds another value**: `CodecError::FixedValueMismatch` on Rust (the enum is
  `#[non_exhaustive]`, so a match with a wildcard arm compiles as before), `SCE_FORGE_CODEC_FIXED_VALUE_MISMATCH`,
  28, on C11, `::SCE::Forge::CodecError::FixedValueMismatch`, 27, on C++, `codec.ErrFixedValueMismatch` on Go, and
  `CodecError.FixedValueMismatch` on Kotlin, a new object of the sealed class: a `when` over `CodecError` with no
  `else` names it or stops compiling, `FixedValueMismatch`, a new subclass of `CodecError`, on Python, which
  an `except CodecError` catches as it catches every other, and `CodecError.fixedValueMismatch` on Swift, a new
  case of the enum: a `switch` over `CodecError` with no `default` names it or stops compiling. A field of an
  enum is compared by its number, so a number no variant declares is this error and not the undeclared value's. `value=` keeps its meaning: it seeds the default instance, and no decode holds a frame to it.
- **Every backend prints a fixed value.** C11, Go, Kotlin and Swift each print one in a codec they print from its
  plan (ADR 0081); a codec whose plan holds a form the backend's printer does not lower is refused by name
  (`generate/unsupported-feature`), the element and the form named, and so is every document that imports it. A C11 value whose every field is fixed holds one
  `char _reserved`, as a value of no field does. A Go value's zero value encodes with the fixed bits, and
  `New<Codec>()` holds them in the carrier it presents. A Kotlin value whose every field is fixed is a plain class
  with no property, every instance of it equal to every other, since Kotlin admits no data class of no property.
  A Python value whose every field is fixed is a dataclass of no field, and a Python module imports
  `FixedValueMismatch` only where its decode raises it. A Swift value whose every field is fixed is a struct of no
  stored property, and its source protocol requires none.
- **What a document may not fix is refused with codes that exist.** `validation/attribute-rule-violated`: a value past
  the element's width, a number no variant of the enum declares, `fixed` beside `value=`, `fixed` on a flag of an
  `<sce:peek-byte>`, and `sce:fixed` on a field of another type or size, on an `<sce:flags>` carrier, beside
  `sce:quantity` or beside `sce:present-if`. `codec/constraint-on-derived-element`: an element another declaration
  derives (a length or count field, a variant's tag or a flag it covers, a dispatched flag, the flag a chain ends on
  and what a chain tells its entries apart by), and a `sce:present-if` that reads a fixed flag.

## A procedure or a validator holds the unit of an import under `v_`, and a host reads it by its alias (ADR 0213, step 6c)

Landing: the commit that adds this section. Every generated procedure and validator that imports a codec or a
filter changes text on all seven backends; a consumer that commits one generates it again. No diagnostic code is
added.

The unit a procedure or a validator holds for `<sce:import kind="codec" src="..." as="frame"/>` (or a filter) was a
member spelled from the alias, beside the members the generated type has for itself. It is a member under the
prefix a variable is held under (`v_frame` on Rust, C++, C11 and Python, `vFrame` on Kotlin, Go and Swift), and
what a host wrote to reach it is:

| Backend | Kind | Before | Now |
|---|---|---|---|
| Rust | procedure, validator | `sm.frame.msg_id = 7;` and `let id = sm.frame.msg_id;` (a public field) | `sm.frame().msg_id = 7;` and `let id = sm.frame().msg_id;` (`pub fn frame(&mut self) -> &mut CodecSimpleFrame`) |
| Python | procedure, validator | `sm.frame.msg_id = 7` | unchanged: `frame` is a property. `sm.frame = other` is `sm.v_frame = other` |
| Go | validator | `v.Frame.MsgId()`, `v.Frame = other` (an exported field) | `v.Frame().MsgId()`, `*v.Frame() = other` (`func (v *X) Frame() *T`) |
| C++ | validator | `v.frame_ = other;` (a member of the `struct`) | `v.v_frame = other;` |
| C11 | validator | `state.frame_` (a member of the state the host declares) | `state.v_frame` |

- **Nothing else could name the unit**: it is a private member of a C++, Kotlin or Swift procedure and of a
  Kotlin or Swift validator, a field of the unexported `policy` of a Go procedure, and a local of the function
  that runs a C11 procedure.
- **The Rust reader borrows the procedure or the validator mutably.** A host that read the field through a shared
  reference holds the unit mutably now, as `run_to_completion` and `validate` already ask.
- **No reader is written under a name the generated type has for something else**: on Rust a function of the
  struct (`new`, `default`, `validate`, `run_to_completion`, `done_data`, a setter `set_<input>` and the rest of
  `sce_build::forge::generator::RUST_PROCEDURE_FUNCTIONS` and `RUST_VALIDATOR_FUNCTIONS`); on Python a name that
  begins with `_`, `validate`, `run_to_completion`, `set_service_handler`, `property`, or an attribute or a setter
  spelled from the document's own names; on a Go validator `Validate`. On Go and Python a document that imported
  under such an alias did not build or lost the method. On Rust it built, the public field standing beside the
  function, and its host has no name for the unit now: import under another alias.
- **A procedure whose import's alias and whose datum or helper a fold spells alike is refused**
  (`validation/folded-code-identifier`, as two variables are): `<sce:import as="Frame">` beside
  `<data id="frame">`. Both are members of the one record now. Rename one.
- **Swift generates a procedure whose import's alias is a member of its class or the property of a datum**, where
  it answered `generate/unsupported-feature`. A consumer that matched that text no longer sees it.
- No tracked document is read otherwise: of the 28 tracked procedures and validators, 13 import, under the aliases
  `frame`, `env` and `smoother` for the kinds that keep state.

## A typed completion stands behind a half of its own, and a C11 record behind `invoke_` (ADR 0213, step 8b)

Landing: the commit that adds this section. Every generated machine with a typed host-run `<invoke>` changes text
on Rust, C++, Kotlin and C11; a consumer that commits one generates it again. No diagnostic code is added.

A typed host-run invoke's completion was `complete_<id>`, the half the engine's own `complete_host_invoke` begins
with: an `<invoke id="host_invoke">` typed with a result was given a function the engine already had, defined
twice on C11 and hiding the engine's on C++. On C11 a record began with the id, so `<invoke id="host">` typed
with a request spelled the machine's own `<machine>_host_request_t`, and the request of `<invoke id="complete_x">`
was the completion of `<invoke id="x_request_t">`. The completion stands behind a half no name of the engine or
the machine begins, and C11's records behind `invoke_`. For `<invoke id="perm" sce:request="PermRequest"
sce:result="PermResult">` in a machine `statechart_host_invoker` (`StatechartHostInvoker`), a host writes:

| Backend | Before | Now |
|---|---|---|
| Rust | `engine.complete_perm(token, result)` (`<Machine>HostInvokers`) | `engine.complete_invoke_perm(token, result)` |
| C++ | `sm.completePerm(token, result)`, `sm.postCompletePerm(token, result)` | `sm.completeInvokePerm(token, result)`, `sm.postCompleteInvokePerm(token, result)` |
| Kotlin | `sm.completePerm(token, result)`, `sm.postCompletePerm(token, result)` | `sm.completeInvokePerm(token, result)`, `sm.postCompleteInvokePerm(token, result)` |
| C11 | `statechart_host_invoker_complete_perm(sm, token, &result)` | `statechart_host_invoker_complete_invoke_perm(sm, token, &result)` |
| C11 | `statechart_host_invoker_perm_request_t`, `statechart_host_invoker_perm_result_t` | `statechart_host_invoker_invoke_perm_request_t`, `statechart_host_invoker_invoke_perm_result_t` |
| Go | `CompleteStatechartHostInvokerPerm(engine, token, result)` | unchanged |
| Swift | `completeStatechartHostInvokerPerm(on: engine, token: token, result: result)` | unchanged |
| Python | `complete_perm(engine, token, result)` (a function of the module) | unchanged |

- **What a host implements does not change**: `start_<id>` and `cancel_<id>` on every backend (`startPerm`,
  `cancelPerm` where the backend writes camelCase), the registration, the fallback, and the records of every
  backend but C11 (`StatechartHostInvokerPermRequest` and `PermRequest`, as before).
- **The engine's own functions do not change**: `complete_host_invoke`, `completeHostInvoke`,
  `CompleteHostInvoke` and their like keep their names on every backend, and a C11 machine still holds what a
  start was handed in `<machine>_host_request_t`.
- **The rename is mechanical**: no name a host wrote before is another's now, and an invoke of any id is
  completed through a name of its own.
## A stream's reader says what it asks its stream for (ADR 0111, amendment of 2026-12-08)

Landing: the commit that adds this section. No generated code changes, and a link reads the pieces of a stream as it
did: `Deframe::feed`, `sce_link_deframe_step` and `sce_link_deframe_feed` hand on the same frames, oversize frames
and lost headers for the same pieces. What is added is the reader's own two questions, which those three are now
written over.

- **`sce_link_runtime::stream` gains `Ask`, `Deframe::ask`, `Deframe::skipped` and `Deframe::stored`**, and
  `sce/forge/link_stream.h` gains `sce_link_ask_t`, `sce_link_deframe_ask`, `sce_link_deframe_skipped` and
  `sce_link_deframe_stored`. A caller that brings a stream's bytes some other way than in pieces asks the reader what
  it wants next, writes no more than that into the slot where the reader says, and tells it how many bytes it wrote:
  the rest of a header, then the rest of the frame the header states, so nothing it reads passes a frame's end.
- **A program that calls `feed` or `step` changes nothing.**

## Each link runtime gathers frames in the slots of a receive pool (ADR 0111, D2 and D4, amendment of 2026-12-08)

Landing: the commit that adds this section. No generated code changes: no generated link calls what is added here
yet, and a link is pumped as it was. What is added is each lane's runtime half of a link that receives over its
`<sce:rx-pool>`, which the generated `pump_over` and `<link>_pump_over` are written over.

- **The world writes where it is told.** `sce_link_runtime::gather::LinkFill` (`fill(room) -> Option<usize>`) and
  `sce_forge_link_fill_fn` of `sce/forge/link.h` (`bool fill(self, room, room_len, &len)`) stand beside `Link` and
  `sce_forge_link_ops_t`, which are as they were: a world that implements neither new one is used as before. Of a
  stream a fill answers its next bytes, at least one and no more than the room; of datagrams the next one whole, one
  longer than the room answered by its own length with its front in the room. Neither waits.
- **The pool is reached through five operations** a generated link supplies over its rx-pool's lending form:
  `sce_link_runtime::gather::RxLend` (`arm`, `room`, `lend`, `give_back`, `release`) and `sce_link_rx_pool_ops_t`
  of the new header `sce/forge/link_gather.h`.
- **`Gather` and `sce_link_gather_t` are what one instance keeps between two pumps**: the slot a frame of its stream
  is partly read into, and whether its last pump found no free slot (`is_starved`, `sce_link_gather_is_starved`).
  `Gather::stream` and `Gather::datagrams`, `sce_link_gather_stream` and `sce_link_gather_datagrams` hand each
  whole frame on in the slot it was read into, with the slot's index, the delivery holding the slot once until the
  call returns; `close` and `sce_link_gather_close` return what the instance holds.
- **The C11 reader alone keeps a frame whose delivery stopped** (`<sce:backpressure>block</sce:backpressure>`): the
  callback answers false, the delivery keeps its hold, `sce_link_gather_is_blocked` answers true, and the next pump,
  or `sce_link_gather_resume`, hands the frame on again first with the count `*done` its deliveries kept.

## A link with an rx-pool is pumped over the pool (ADR 0111, D2 and D4, amendment of 2026-12-08)

Landing: the commit that adds this section. A link is generated as it was unless it names an `<sce:rx-pool>`, imports
that pool as a `buffer-pool`, has an `<sce:inbound>` row, and the pool's `<sce:cache-policy>` is not `maintain`. No
committed link did all four, so no generated tree moves. Such a link gains a second receive path beside `pump`, which
stays; an instance is pumped one way or the other for its whole life.

- **Rust: `pump_over(&pool, deadline_us, inject, refused)`** on the link and on its established-session half, for a
  world that implements `sce_link_runtime::gather::LinkFill`. `pool` is `&<Pool><St>` of the rx-pool's own module for
  any `St: SlotStore`: the deployment's pool over storage it holds (`<Pool>::over`), or the module's own storage where
  the pool is `shared`. `inject` is handed `(SlotIndex, &<Link>Received, &<Framer>)`: the index of the slot the
  event's frame is in, then what `pump`'s `inject` is handed. `is_starved()` and `close_over(&pool)` come with it.
- **C11: `<link>_link_pump_over(self, pool, fill, deadline_us, inject, refused, ctx)`** in `<link>_over.h`, which a
  link with an rx-pool now has whether or not it has a tx-pool; `pool` is `<pool>_over_t *`, `fill` the world's
  `sce_forge_link_fill_fn`, called with the driver's `self`, and `inject` a `<link>_inject_over_fn`, which takes the
  slot's index (`sce_slot_index_t frame`) after `ctx`. `<link>_link_is_starved` and `<link>_link_close_over` come
  with it, and the same three for `<link>_established_session`. `<link>.h` includes `sce/forge/link_gather.h` and
  no pool header, and `<link>_link_t` gains the member `gather`: a program that sizes or copies the struct by hand
  rebuilds.
- **The slot is the delivery's until the frame's last event or refusal was handed on.** An event that outlives the call
  takes a hold of its own (`pool.hold(index)`, `<pool>_over_hold`), reads the frame through `lent`, and the slot
  returns to the pool at the release that leaves no hold. No byte of the frame is copied between the world's fill and
  `inject`.
- **Refusals are `pump`'s, with two readings added.** A stream frame whose header states a length past a slot of the
  pool is read past and refused as `Oversize`, the instance staying open; a datagram longer than a slot is refused as
  `Oversize` by the framer's path with no value of the framer. A pump that finds no free slot stops, leaves what it
  did not read with the world, and answers true to `is_starved` until a pump arms a slot again.
- **Under `<sce:backpressure>block</sce:backpressure>` the C11 path keeps a stopped frame in its slot**, with the
  delivery's hold: `<link>_inject_over_fn` answers whether the consumer took the event, `<link>_link_is_blocked`
  answers true for either path, and the next `pump_over` hands the same event on again before it gives the driver
  its tick. `close_over` releases that hold.
- **`<link>_refuse_header` is written in a C11 stream link's header**, the refusal of a header that `<link>_read`
  raised inline; what `<link>_link_pump` refuses and how is unchanged.
- **A pool that maintains a cache, and a pool the link does not import, give the link `pump` alone**, as before: the
  completion of such a slot invalidates what a call wrote, and a pool the link cannot read is not its to judge.

## A C11 codec that ends in a byte string has a decode that borrows (ADR 0111, amendment of 2026-12-08)

Landing: the commit that adds this section. It adds to a generated C11 codec header and takes nothing away:
`{codec}_t`, `{codec}_decode` and every encode are as they were, byte for byte, and no other backend's codec moves.
The C11 goldens of the codecs it adds to are regenerated (`tests/forge/expected/*.c.h`).

- **Which codecs.** A codec laid out by position, with no variant, whose last field is a byte string
  (`sce:bit-size="tail"`, or `length-ref` with the length a field before it states). A codec with a text, a field
  gated by `sce:present-if`, a list, a chain, an embedded body, a variable-length integer, a field after its payload,
  a variant, or a CBOR or content-line encoding has the one decode, as before.
- **`{codec}_borrowed_t`** has the members of `{codec}_t`, but the byte string is a `sce_forge_bytes_view_t` (`data`,
  `len`, `sce/forge/bytes.h`, which the header now includes) and has no array and no `{field}_len` beside it. The view
  is of the bytes the cursor was made over: it is good for as long as they stand, and a program that keeps the value
  past them copies the bytes out first, or decodes with `{codec}_decode`.
- **`{codec}_decode_borrowed(cursor, out, …)`** takes what `{codec}_decode` takes, flag inputs among them, refuses
  the frames it refuses with the same status, and moves the cursor by the same bytes. The one difference: where the
  deployment gives the byte string a capacity below its bound (docs/adr/0077 §7), `{codec}_decode` answers
  `SCE_FORGE_CODEC_CAPACITY_EXCEEDED` for a frame past it and this decode reads the frame, since its value has no
  array for the capacity to be the size of. The bound (`sce:max-size`) is held by both.
- **Nothing encodes a `{codec}_borrowed_t`.** To write one back, fill a `{codec}_t`, or present the view through the
  codec's source table (`{codec}_encode_source`) where the codec is printed from its plan.

## A C11 link hands on the value that borrows where its row's codec lends (ADR 0111, amendment of 2026-12-08)

Landing: the commit that adds this section. It changes a generated C11 link's header and the C11 machine that imports
such a link; no Rust link or machine moves, and a link none of whose rows decodes by a codec that lends is written as
it was. Of the committed links, the four whose message `stream_header_message.scxml` decodes change:
`link_events_stream`, `link_events_stream_blocking`, `link_events_gathered` and `link_events_gathered_blocking`.

- **Which events.** An event every `<sce:inbound>` row of which names a `decode` whose codec has
  `{codec}_decode_borrowed` (the section above), and none of which names `each`. An event one of whose rows carries
  the framer's own value, or an entry of a list, is handed on as before, whatever its other rows decode by: the rows
  of one event carry one type.
- **`{link}_received_t`: the member of such an event is `const {codec}_borrowed_t *`**, where it was
  `const {codec}_t *`. A host's `inject` that read the byte string as `value->{field}` and `value->{field}_len` reads
  `value->{field}.data` and `value->{field}.len`; every other member is read as it was. The view is of the frame
  where the link received it (the room `{link}_link_pump` was handed, the driver's frame, or the slot of the receive
  pool under `{link}_link_pump_over`), and stands for as long as that does: for the call, or for as long as a hold of
  the slot is kept. The link copies no byte of the string, and its pump no longer keeps an array of the string's
  bound on its stack.
- **The framer's own value is not lent.** `{link}_deliver` decodes the frame by `{framer}_decode` as before, so a
  framer that reads its payload holds a copy of it for the call. A link whose frames are long states a framer that is
  its header alone and reads the payload by a row's codec.
- **A capacity the deployment gives the byte string (docs/adr/0077 §7) no longer refuses a frame at such a row.** The
  bound (`sce:max-size`) is held as before; the capacity sizes the array of `{codec}_t`, which the row no longer
  fills.
- **A C11 machine that imports the link** aims its record's view where the link's view points
  (`_row->{field}.data = received->value.{member}->{field}.data`), so under the drive the event's data is read in the
  frame itself. A post made through `{machine}_post_{link}` keeps the bytes in the slot of the inbox, as it keeps any
  byte string a record lends. The record, the functions a host calls and what a statechart reads of `_event.data`
  are unchanged.

## A C11 machine's posted event holds its frame's slot in the receive pool (ADR 0111, D2 and D4)

Landing: the commit that adds this section. It changes a generated C11 machine that imports a link pumped over its
`<sce:rx-pool>` (the section "A link with an rx-pool is pumped over the pool") one of whose rows decodes by a codec
that lends (`{codec}_decode_borrowed`), where the machine's own readers read typed data: no script engine and no
autoforwarded child. No committed machine imported such a link, so no generated tree moves; every other machine,
and every Rust machine, is written as it was.

- **`{machine}_post_{link}` takes the frame's index**: `(sm, instance, frame, received, header)`, `frame` a
  `sce_slot_index_t` after the instance's handle, for every row of that link. A host's `{link}_inject_over_fn`
  hands on the `frame` it was handed. `{machine}_receive_{link}` is unchanged.
- **`{machine}_register_link_frames_{link}(sm, pool)`** registers the `{pool}_over_t` the link is pumped over,
  once, after `_init` or `_restore` and before the first post. The machine's header includes `{pool}_over.h`. A pool
  the pumping context and the driving context both move is `<sce:sharing>shared</sce:sharing>`.
- **A row whose byte string is a view of its frame is posted with no byte copied.** The post takes a hold of the
  frame's slot (`{pool}_over_hold`), and the entry of the inbox keeps the record, its view aimed at the slot, and the
  slot's index. The machine releases the hold (`{pool}_over_release`), on the context that drives it, when the
  macrostep of the event is complete, or where the entry ends without one: an event of an instance its link's table
  no longer holds, an event the run never saw, a queue with no room. The slot returns to the pool at the release
  that leaves no hold. A deployment sizes the pool for the frames its machine has posted and not yet processed.
- **The slot of `_event.data` holds nothing of such a row** (`{MACHINE}_DATA_LEN`): an entry of the queues and of the
  inbox no longer holds the bound of the row's byte string. A row that views nothing of the slot, one that carries
  the framer's own value or decodes by a codec that lends nothing, is posted as before, the bytes its record lends
  kept in the entry's slot.
- **`SCE_LINK_POST_UNFIT` has three more causes, for a row that holds**: no pool is registered; `frame` names no
  slot the pool has lent, as `sce_slot_index_none()` does, which a host hands on from `{link}_link_pump`, the pump
  that is handed no pool; or a byte string of the value does not lie in that slot. Nothing is posted, held or
  counted as the inbox's refusal. A post the inbox has no room for answers as before and holds nothing.
- **`_destroy` releases what the machine still holds**, in the external queue, as its current event and in its
  inbox, so the pool outlives the machine. `_init` and `_restore` construct a machine and read nothing of the
  storage they are handed: a host that makes a machine where one stood calls `_destroy` on that one first, and
  registers the pool again after.
- **`{machine}_event_with_meta_t` gains `framed` and `frame`** in such a machine. A host that fills one to raise an
  event zeroes it, as before, which leaves `framed` false; an event that says it holds a slot and is not the post's
  is refused where a queue would keep it.

## A hold of a shared Rust pool's lent slot is a value (ADR 0111, D4, amendment of 2026-12-09)

Landing: the commit that adds this section. It adds four names to `sce_portable_bytes`, which a generated machine
reaches as `sce_rust_runtime::portable`, and one implementation to the generated Rust module of a buffer pool whose
`<sce:sharing>` is `shared`. Nothing a consumer calls is changed, an `owner`'s pool is written as it was, and no
committed generated tree holds a shared pool's Rust module.

- **`FramePool`** is a pool as a hold reaches it: `hold(index)`, `release(index)` and `frame(index)`, the address
  and length of a lent slot. It is an `unsafe` trait and `Sync`. A generated shared pool implements it for
  `{Pool}<St>` over every storage that is `Send`: its own (`Owned`) and the caller's (`Over<'_>`). A crate that
  includes such a module names `sce-portable-bytes` already, for `SlotIndex`.
- **`FrameHold::take(pool, index)`** takes one hold of the lent slot `index` names in `pool`, a `&'static`
  reference to a `FramePool`, and answers none where the pool holds no such slot lent. A clone takes another hold,
  and the drop releases, so a holder writes no release. A pool declared in a `static` is such a reference
  (`{Pool}::new()` is `const`); one made at run time over a `&'static mut` buffer is leaked once where it is made.
- **`bytes_of(part)` and `text_of(part)`** answer a `FrameBytes` and a `FrameText` of a part of the frame: a view
  that holds the slot by a hold of its own, dereferences to the `[u8]` or the `str` where it lies in the slot, and
  copies nothing where it is made or cloned. They answer none for a part that does not lie in the slot. Two views
  are equal when their bytes are.
- **The pool's own `hold`, `release` and `lent` are unchanged**, and a release by index of a hold a value took
  returns a slot its views still read: a caller that holds by value releases by dropping it.

## A Rust machine's posted event holds its frame's slot in a shared receive pool (ADR 0111, D2 and D4)

Landing: the commit that adds this section. It changes a generated Rust machine that imports a link pumped over its
`<sce:rx-pool>` (the section "A link with an rx-pool is pumped over the pool") whose pool is
`<sce:sharing>shared</sce:sharing>`, one of whose rows carries a record that holds a text or a byte string, where the
machine's own readers read typed data: no script engine and no autoforwarded child. No committed machine imported
such a link, so no generated tree moves; a machine whose link receives into an `owner`'s pool, or into none, is
written as it was, and so is every C11 machine.

- **`post_{link}` of `{Machine}Post` is handed the pool and the frame's index**: `(link, frames, frame, received,
  header)`, `frames` the link's rx-pool as `&'static {Pool}<St>` over any storage that is `Send`, and `frame` the
  `SlotIndex` the link's `pump_over` hands its `inject`, for every row of that link. A pool declared in a `static`
  is such a reference. `receive_{link}` is unchanged.
- **A row whose record holds a text or a byte string is posted with no byte copied.** The record holds each, present
  or optional, as a `FrameText` or a `FrameBytes` (the section "A hold of a shared Rust pool's lent slot is a
  value"), which holds the slot and dereferences to the `str` or the `[u8]`, in place of the owned text or byte
  string; every reader of `_event.data` reads it as before. No inject seam makes a row's payload, so a host that
  posts and reads meets no other change.
- **The slot is the pool's again where the engine drops the event**: where it takes the next event or returns to its
  host, where it discards the event of an instance its link's table no longer holds, and where an inbox or a queue
  that holds it is emptied or dropped with its engine. A deployment sizes the pool for the frames its machine has
  posted and not yet processed.
- **The post answers `sce_rust_runtime::FramePostRefusal`**: `Inbox`, the inbox's refusal as before, or `Unfit`,
  where `frame` names no slot the pool holds lent or a text or a byte string of the value does not lie in that
  slot. Either way nothing is held. A row whose record holds no text or byte string is posted as the record it owns,
  whatever `frame` names.

## A Rust machine's posted row copies its text and bytes onto the heap (ADR 0111, amendment of 2026-12-09)

Landing: the commit that adds this section. No committed generated tree imports a link, so none moves.

- **A posted record holds each text and byte string on the heap.** Where a Rust machine's post copies a row's value
  (a link with no rx-pool, one over an `owner`'s pool, or any link of a machine whose own readers read the text of
  every event), the record of the row's event holds each text and byte string, present or optional, as
  `SceString<N, sce_rust_runtime::portable::Heap>` and `SceBytes<N, sce_rust_runtime::portable::Heap>`, where it
  held `SceString<N, SceStorage>` and `SceBytes<N, SceStorage>`. The bound is the same. A machine that reads text
  lifts the record out of that text onto the heap too. The machine's payload is a few words whatever a row's bound,
  so a machine whose row carries a byte string of hundreds of KiB runs on a small stack.
- **A reader of the record reads it as before.** `payload.data()` and every duty and guard read the borrowed form,
  as `&str` and `&[u8]`. Code that names a field of the record by its type writes the `Heap` storage; code that
  compares or copies it is unchanged, since both storages compare and convert (`From`) to one another.
- **Unchanged**: the post's signature and its refusal, the drive, and a link over a `shared` pool, whose record
  views its frame.

## A stream's reader hands on the refusal its framer's judgment made (ADR 0111, amendment of 2026-12-07)

Landing: the commit that adds this section. A generated link refuses the same headers for the same reasons as
before; what changes is that it decodes a header its framer refuses once, to judge it, where it used to decode it a
second time to learn the reason. A consumer that calls the stream reader or the gathering reader itself rewrites
its judgment.

- **Rust: a judgment answers `Result<(), J>`.** `Deframe::feed` and `Deframe::stored` take
  `FnMut(&[u8]) -> Result<(), J>` where they took `FnMut(&[u8]) -> bool`, and hand on the new
  `sce_link_runtime::stream::Framed<'_, J>`: `Frame`, `Oversize`, `Refused { header, refused }` with the
  judgment's `Err`, and `Lost { header }` for a length shorter than the header, of which the judgment is not asked.
  `Read` is now `feed_unjudged`'s alone. `Gather::stream` takes the same judgment and hands on
  `Gathered<'_, J>`, which gains `Refused { header, refused }`; `Gathered::Lost` is a short length or a slot that
  holds no header. A consumer that judged by `bool` answers `Ok(())` for `true`; one with no judgment passes
  `|_| Ok::<(), core::convert::Infallible>(())` and matches `Refused { refused, .. } => match refused {}`.
- **C11: a judgment answers a status.** `sce_link_header_ok_fn` is now `sce_link_judge_fn`, returning `int`: 0
  takes the header, any other value is the refusal. `sce_link_read_t` and `sce_link_gathered_t` gain `int refused`,
  that value for a lost header the judgment refused and 0 otherwise. A judgment that returned `true` returns 0, and
  a NULL judgment still judges no header.
- **A generated link's judgment is `judge_header`** in both lanes (`<link>_judge_header` in C11), where a link whose
  length counts the whole frame wrote `header_ok`; neither is public. A Rust link of such a framing refuses a short
  length in `refuse_short` and a refused header in `refuse_lost`.

## A framer's header that holds a fixed value can refuse a header (ADR 0100 section 3, ADR 0111)

Landing: the commit that adds this section. No committed link frames a stream by a framer whose header holds a
`fixed` field or flag, so no generated tree moves.

- **A header field or flag that states the one value every frame holds is judged.** Its decode refuses any other
  value (`FixedValueMismatch`), so a link that frames a stream by such a framer's header now reads it as one whose
  header can be refused (`forge::link_framing::HeaderJudge::Refusing`): it gains `closes`, `is_lost` and the
  framer's judgment, a refused header closes the instance, and nothing after it is read. It used to read such a
  header as one that states a frame whatever it held, and refuse the frame whole.

## The C forge runtime's headers are `sce/c/forge/*.h` (ADR 0111, order step 4)

Landing: the commits that add this section. The C forge runtime's headers move from `sce/forge/` to `sce/c/forge/`
under the same include root (`backends/c/forge-runtime/include`, installed as `include/sce-c/forge-runtime`), and
the C++ forge runtime keeps `sce/forge/`. Every generated C11 file is written again: the C11 goldens
(`tests/forge/expected/*.c.h`) and the committed C11 trees (`backends/c/runtime/include/sce/generated`,
`backends/c/runtime/seams/generated`) move with it. No Rust, C++, Go, Kotlin, Python or Swift file moves.

- **C written by hand against the runtime includes the new name.** `#include "sce/forge/bytes.h"` is
  `#include "sce/c/forge/bytes.h"`, and so for every header of the C runtime (`algorithm.h`, `codec.h`, `wire.h`,
  `optional.h`, `map.h`, `link.h`, `queue.h` and the rest): a seam's body, a host's link driver, a test. The
  include directory a build gives is the one it gave; only the name under it changes. Generated C11 follows the
  generator and needs nothing.
- **A runtime header's guard is `SCE_C_FORGE_<NAME>_H`**, where it was `SCE_FORGE_<NAME>_H`. Code that tested a
  guard to learn whether a header was included tests the new name.
- **A generated C11 header's guard is `SCE_C_GENERATED_<NAME>_H`**, where it was `SCE_FORGE_<NAME>_H`, the guard the
  C++ header of the same document has: a C++ unit that included both lanes' header of one document (the standard
  `error_reason.h`) read the second as empty. The C++ guards are unchanged.
- **A target may link both forge runtimes.** CMake no longer refuses a target that links `SCE::sce_forge_runtime`
  (through any C++ tier) and `SCE::forge_runtime_c`, and the interface property `SCE_FORGE_RUNTIME` is gone: a C++
  program that calls a C library generated in the C11 lane includes the library's headers beside the C++ ones in
  one unit. In Bazel the C runtimes are cc targets: `@sce//:sce_c_runtime`, `@sce//:sce_forge_runtime_c` and
  `@sce//:sce_seam_runtime_c` go among the `deps` of any `cc_library`, `cc_binary` or `cc_test`, where a cc rule
  refused them before.
- **`sce_c11_library` of `@sce//:sce_codegen.bzl` is removed.** A library of C written by hand against the runtimes
  is a `cc_library` that names them: `sce_c11_library(name = "bodies", srcs = [...])` is
  `cc_library(name = "bodies", srcs = [...], implementation_deps = ["@sce//:sce_forge_runtime_c",
  "@sce//:sce_seam_runtime_c"])`, the runtimes its default named. `sce_generated_library` is called as it was.
- **`sce/types.h`, `sce/number_text.h` and `sce/payload_reading.h` open `extern "C"`**, as the runtime's other
  headers do. They hold types and `static inline` functions alone, so nothing a program links changes.
## A procedure's function that takes an event's data is named in the generator's space (ADR 0213, step 6d)

Landing: the commit that adds this section, after `787a928d473` and `974c0b173a1`. Every generated forge procedure
changes text on C++, Rust and Go; a consumer that commits one generates it again. No diagnostic code is added and no
document changes.

The function the procedure runtime calls with an event's data was spelled as a setter a host calls, so an input
`pendingEventData` had its setter beside the runtime's: on C++ an overload, or one function defined twice where the
input is text. It is the generator's function, and is named in the generator's space:

| Backend | Before | Now |
|---|---|---|
| C++ | `void setPendingEventData(std::string)`, called by `SCE::Forge::run_procedure` | `void sceSetPendingEventData(std::string)` |
| Rust | `ProcedurePolicy::set_pending_event_data(&mut self, String)` (`sce_forge_runtime::procedure`) | `ProcedurePolicy::sce_set_pending_event_data(&mut self, String)` |
| Go | `ProcedurePolicy.SetPendingEventData(string)` (`forge`) | `ProcedurePolicy.SceSetPendingEventData(string)` |
| Kotlin | `ProcedureStateMachine.pendingEventData`, a `protected var` | the same property, whose setter is private |
| Python, Swift, C11 | unchanged | unchanged |

- **What a host calls does not change**: `runToCompletion`, `setServiceHandler`, the setter of each input and
  helper (`set<Name>`, `set_<name>`), and `execute`. An input named `pendingEventData` now has its own setter on
  every backend.
- **A policy written by hand renames one function.** A consumer that implements the Rust trait, the Go interface or
  the C++ policy shape of `run_procedure` itself writes the new name; a call of the old name is a compile error on
  each. A Kotlin subclass written by hand that assigned `pendingEventData` no longer compiles: the base's run loop is
  its only writer, and a subclass reads it.

## A typed invoker is registered behind a half of its own, and C11's table behind `invoker_of_` (ADR 0213, step 8c)

Landing: the commit that adds this section. Every generated machine with a typed host-run `<invoke>` changes text
on Rust, Kotlin and C11; a consumer that commits one generates it again. No diagnostic code is added and no
document changes.

The registration of a typed invoker was `register_<type>_invoker` on Rust and `register<Type>Invoker` on Kotlin,
the shape of the engine's own `register_mesh_rpc_invoker`: an `<invoke type="mesh-rpc">` the host serves was
given the engine's function. On C11 the table, its adapter and the registration began with the type
(`<machine>_<type>_invoker_t`), so a type could spell the completion of another invoke or the registration of a
link's sender. And a fold made `camera-v1`, `camera_v1` and `camera.v1` one name on every backend. For
`<invoke type="x-sce-host">` in a machine `statechart_host_invoker` (`StatechartHostInvoker`), a host writes:

| Backend | Before | Now |
|---|---|---|
| Rust | `engine.register_x_sce_host_invoker(host)` | `engine.register_invoker_of_x_sce_host(host)` |
| Kotlin | `sm.registerXSceHostInvoker(host)` | `sm.registerInvokerOfXSceHost(host)` |
| C11 | `statechart_host_invoker_x_sce_host_invoker_t table;` | `statechart_host_invoker_invoker_of_x_sce_host_t table;` |
| C11 | `statechart_host_invoker_register_x_sce_host_invoker(&registry, &table)` | `statechart_host_invoker_register_invoker_of_x_sce_host(&registry, &table)` |
| C++ | `sm.registerXSceHostInvoker(host)` | unchanged |
| Python | `register_x_sce_host_invoker(engine, host)` (a function of the module) | unchanged |
| Go | `RegisterStatechartHostInvokerXSceHostInvoker(engine, host)` | unchanged |
| Swift | `registerStatechartHostInvokerXSceHostInvoker(on: engine, invoker: host)` | unchanged |

- **What a host implements does not change**: the invoker interface (`<Machine><Type>Invoker`, `<Type>Invoker`),
  its `start_<id>` and `cancel_<id>`, the fallback, the records and the completions keep their names, and the
  host's registry is keyed by the type as written.
- **A type outside lower kebab case is spelled apart from every other** on every backend: `camera.v1` gives
  `z0zcameraz2ezv1` (`Z0zcameraz2ezv1` where the backend writes Pascal case), so its invoker and its
  registration change name everywhere. No tracked document types such an invoke.
- **The rename is mechanical**: no name a host wrote before is another's now.

## A C11 algorithm's working lists are held in its destination (ADR 0082 §7)
## A C11 algorithm takes its working lists in a struct of their own (ADR 0082 §7)

Landing: the commit that adds this section. It changes the C11 signature of an algorithm whose body builds a
working list beside its output (SCE_FORGE.md §4.12, v2): in the standard library `sce:std/mesh/causal_cut` and
`sce:std/hash/sha256`. Every other algorithm's header is written as it was, and none of their calls changes.

- **The header declares `<symbol>_work_t`**, a struct of the working lists the body builds, each a
  `struct { T items[N]; size_t len; }` of its own bound: `causal_cut_work_t` and `sha256_work_t`. A host neither
  reads nor writes its members.
- **The function takes `<symbol>_work_t *` after its destination**, before the failure record where it declares
  `may-fail`: `causal_cut(known, entries, &out, &work, &failure)`. The destination `<symbol>_list_t` or
  `_bytes_t` is the one it was, member for member, so a host that keeps, copies or queues it carries nothing more.
- **The host holds the work for the call**: about 36 KiB for `causal_cut_work_t` (its 4096 member bits and four lists
  of 64), about 340 bytes for `sha256_work_t`. That storage was the function's frame; a host that calls on a small
  stack holds it in static storage or in the object that makes the call, as a generated machine holds it in its
  `scratch`. Nothing in it outlives the call, so one work serves every call that is not live at the same time.
## An algorithm states the bound of every parameter and loop (ADR 0169, D2)

Landing: the commits that add this section. Every loop of an algorithm and every value it is handed now has a bound
the build knows.

- A parameter of a text, a byte string, a list, a map or a set, an optional one among them, that states no bound is
  refused at its type with the new code `algorithm/param-unbounded`. Write the most the argument holds in the type's
  outermost bracket: a number (`bytes[256]`, `list<uint16>[64]`, `optional<string[32]>`), a named limit
  (`list<record:Entry>[merge_entries=1024]`) or, in a generic, a bound parameter (`bytes[$N]`).
- A `<sce:while>` that states no `max-iter` is refused on its `cond` with the new code `algorithm/while-unbounded`,
  whose fix adds the attribute. Write the most passes the loop makes: a number, a named limit
  (`max-iter="merge_values=512"`) or, in a generic, an expression of its bound parameters.
- A call hands a parameter only an argument whose bound is at most the one the parameter states, from an algorithm
  (`expression/type-mismatch`) and from a statechart that lends its variable (`expression/unsupported-construct`).
  The parameters of the standard library state their bounds now: a document that hands one of them a list or a byte
  string declared larger is refused at the call, and states a smaller bound or a matching named limit there.
- A `match` over `DiagnosticCode` names `AlgorithmParamUnbounded` and `AlgorithmWhileUnbounded`. Rust code that
  builds an `AlgorithmStmt::While` gives `max_iter` a `Bound`, no longer an `Option`; the forge-AST carries
  `max_iter` on every `while` statement.
- A generated tree changes only where a standard algorithm's loop was rewritten (`register_values` counts its values
  first, `merkle_diff` walks a node's children by digit); what each returns is unchanged.

## A call of an algorithm is held to a budget of ticks (ADR 0169, D2 item 5)

Landing: the commits that add this section. What a call of an algorithm costs is now a term of the bounds its document
states, and the build holds its value at the build's limits to a budget.

- An algorithm whose cost passes its budget is refused before any backend renders it, with the new code
  `obligation/cost-over-budget`; the message prints the term (`7*|known|^2 + 3*|known| + 6`), the value of each
  bound it reads and its value in all. The default budget of a call is 2^24 ticks. Make the work smaller, or declare
  the budget it needs in the signature, `<sce:budget ticks="N"/>`, after the parameters, the return and the
  postconditions.
- The standard algorithms whose work needs more declare their budgets now (`sheet_settle`, `merkle_prune` among
  them), so a generated tree's `source-hash` and its `SCE-MAP` lines move; what each returns is
  unchanged.
- A `match` over `DiagnosticCode` names `ObligationCostOverBudget`. Rust code that builds an `AlgorithmSignature`
  gives it `budget` (`None` for the default); a `match` over the page's `Word` names `Word::Budget`; code that
  builds an `ImportContext` gives it `cost` (`None` where nothing reads it). The forge-AST carries `budget` on a
  signature that declares one, and a pseudo page writes it as `budget N`.

## A macrostep of a statechart is held to a budget of ticks (ADR 0169, D2 item 5)

Landing: the commits that add this section. What a macrostep of a statechart costs is now a term of the bounds its
document states, and the build holds its value at the build's limits to a budget, where the machine is generated.

- A machine whose macrostep passes its budget is refused on every lane with `obligation/cost-over-budget`: the most
  microsteps the bound of its internal queue admits times what one microstep may cost, a call of an imported algorithm
  at the callee's term. The default budget of a macrostep is 2^26 ticks; a machine that needs more declares it as a
  child of `<scxml>`, `<sce:budget ticks="N"/>`. A cost that reads a length with no value at the build (a script,
  the start of an `<invoke>`, a queue whose bound is not proven) is not judged.
- A machine that declares a budget over a cost with no value at the build is refused with
  `obligation/budget-over-unbounded-cost` at `validation`, why the cost has none in the message and the budget as
  written in `actual`: such a budget would read as a bound and bind nothing. Bound the cost, or remove the
  `<sce:budget>`; a machine that declares none is not refused for it.
- `sce:std/shared/record_list` counts a refusal with `saturatingAdd` in its handler of `error.execution`: at
  4294967295 refusals the count stays there, where the handler raised `error.execution` again for each refusal past
  it and the macrostep did not end. A generated tree's `source-hash` moves, and every count below the largest is
  unchanged.
- A deployment may declare `reaction_budget_ticks:`, the most ticks one macrostep of any machine it places may
  cost; a machine past it is refused with the same code at `generate`, so the code's `stage` is `validation` or
  `generate`.
- Rust code that builds an `SCXMLModel` field by field gives it `budget` and `reaction_budget` (`None`), a
  `DeployConfig` `reaction_budget_ticks` (`None`), and a `ForgeCompileOptions` `count_ticks` (`false`, which leaves
  every generated byte as it was); a `match` over the page's `Word` names `Word::ClauseBudget`. `count_ticks` is a
  measurement for tests on the Rust lane alone, against the runtime's `ticks` feature, never a product build.

## A budget may be a term of named limits (ADR 0169, D2 item 5)

Landing: the commits that add this section. `<sce:budget ticks>` takes a term of named limits beside a number:
`name=N` written as a type's bracket writes a named bound, joined by `+` and `*` with parentheses, read at the
build's limits as every bound that names the limit is.

- Rust code that reads `AlgorithmSignature::budget` or `SCXMLModel::budget` reads a
  `sce_build::forge::budget::DeclaredBudget`: `ticks`, the value at this build, and `term`, the term as written
  (`None` for a number). Code that builds one gives `DeclaredBudget::of(n)` or `None`.
- The forge-AST writes `budget` as an object, `{"ticks": N}` or `{"ticks": N, "term": "..."}`, where it wrote a
  number. A pseudo page writes the term where the document wrote one, and reads a budget it does not take as a
  refusal where it used to read it as no budget.
- The grammar takes `ticks` as text of digits, lower-case letters, `_`, `=`, `+`, `*`, parentheses and spaces; the
  parser refuses a spelling that is neither a number nor a term (`validation/attribute-rule-violated`).

## A generic's budget may be a term of its bound parameters (ADR 0169, D2 item 5)

Landing: the commits that add this section. A generic algorithm's `<sce:budget ticks>` may name its bound parameters
as a bound of it does, `ticks="8 * $N + 16"`, and each instance writes it as its number at its arguments.

- A generic that imports nothing and takes only bound parameters is compared with its budget once, where it is read:
  within it coefficient by coefficient, every instance is; with neither its cost nor its budget reading a parameter,
  a cost past the budget is refused at the generic as `obligation/cost-over-budget`, with no instance. Every other
  generic is judged on each instance, as before.
- `DeclaredBudget::ticks` of a budget of parameters is the least value it takes at any instance, each parameter at 1;
  `DeclaredBudget::over_parameters` says which budget that is. The grammar's `ticks` takes `$` as well.

## An obligation may be exempted with its reason (ADR 0169, D4)

Landing: the commits that add this section. `<sce:exempt obligation="cost" reason="..." answers="..."/>` in an
algorithm's `<sce:signature>` waives the budget a call of it is held to, and as a child of `<scxml>` the budget of a
macrostep of the machine its root declares or the default; a deployment's `reaction_budget_ticks` still holds.

- Three new codes, each at `validation`: `obligation/exemption-without-reason` (a reason absent or empty),
  `obligation/exemption-not-exemptible` (`well-formed`, `total`, `ends`, `bounded`, `inductive` or
  `seam-contract`, never waived), and `obligation/exemption-matches-nothing` (a kind no obligation is derived of,
  or a cost exemption of a call or a macrostep within its budget, or whose cost has no value at the build: remove it).
- The obligation manifest (`sce-codegen formal obligations`) carries `exemptions`, every exemption of the documents
  with the obligation, the element it stands on, the reason and what answers it, and the listing counts them.
- Rust code that builds an `AlgorithmSignature` or an `SCXMLModel` field by field gives it `exemptions`
  (`Vec::new()`); a `match` over `DiagnosticCode` names the three codes; a `match` over the page's `Word` names
  `Word::Exempt` and `Word::Answers`. The forge-AST carries `exemptions` on a signature and a machine that declare
  one, and a pseudo page writes each as `exempt <obligation>` with its `reason` and `answers` nested under it.
- The standard algorithms whose cost is a square of `merge_entries` or `merge_values` (`orset_union`, `orset_live`,
  `undo_set_readds`, `register_values`) declare their budgets as terms of that limit, so a build that moves it, as the
  build of a team at 65536 does, holds them to a budget that moved with it; a generated tree's `source-hash` and its
  `SCE-MAP` lines move, and what each returns is unchanged.
## A C11 algorithm is lent its wide values and writes its value through its caller's pointer (ADR 0175, D11)

Landing: the commit that adds this section. It changes the header of every C11 algorithm a consumer calls itself,
from a host or from code of its own; a machine's call through its adapter and one algorithm's call of another are
regenerated with it, and the committed C11 trees name no algorithm a consumer calls by this signature.

- **The arguments are `(in..., [maps], out, [work], [failure])`.** A record, an optional record and a union the
  algorithm takes are lent by a const pointer (`const WidePagePayload_t *page`), never copied into its frame; a
  number, a `bool`, a value of an enum and an optional one of them are passed by value as before, and a text, a byte
  string, a list and a map are passed as the views they were.
- **The value is written through `T *sce_out_`, after the arguments, where it is a record, an optional record or a
  union, and wherever the algorithm declares `may-fail`.** A list, a byte string, a text built in a buffer and a map
  are written into the caller's destination as before, and `sce_out_` is not declared then. A caller that keeps none
  of a record, an optional record or a union hands `NULL` for `sce_out_`, and the algorithm writes nothing there.
- **No argument overlaps the place `sce_out_` names.** The parameter is `T *SCE_RESTRICT sce_out_`, and the header
  says so above the function. `SCE_RESTRICT` (`sce/portability.h`, which the header includes) is `restrict` in C
  and `__restrict` in C++, so a C++ unit still includes the header. The algorithm writes that place part by part,
  its bytes zeroed first, while it still reads its arguments: a host that hands one struct both as an argument and
  as the place (`relabel(&p, 3u, &p)`) reads a zeroed text back. Hand a place of its own and copy it where the value
  belongs. Two arguments may name one value.
- **A `may-fail` function answers `bool`** and takes `sce_forge_algorithm_failure_t *` last, where it records the
  error (`.failed`, `.error`) when it answers `false`. A call that answers `false` leaves `*sce_out_` as
  its caller handed it: a narrow value is computed and its failure read before the place takes it. An algorithm that cannot fail and writes through `sce_out_` answers `void`; any other answers
  its value as before.
- **`<symbol>_result_t` is gone for algorithms.** Write
  `T value; sce_forge_algorithm_failure_t why = { false, SCE_FORGE_ALGORITHM_OVERFLOW };` and
  `if (!symbol(args..., &value, &why)) { ... why.error ... }` where the code read `r.ok`, `r.why` and `r.value`.
  A lookup, a validator and a procedure keep their `_result_t`.
- **`<symbol>_take(&failure, args...)` takes the arguments**, where it took the result struct, for an algorithm that
  may fail and answers a number, a `bool`, a value of an enum or a text: it calls the algorithm and answers the
  value, or a zero once it recorded the failure. A record, an optional record or a union has no `_take`; its type is
  named `<symbol>_value_t` for a caller that declares a place it keeps none of.
## A deployment says what clients may subscribe to: `subscribable:` (ADR 0152, D1 and D9)

Landing: the commit that adds this section. A deployment that writes no `subscribable:` reads, generates and runs as
before; no generated tree moves.

- **A machine entry takes `subscribable:`**, a list of `{ value, audience }` (`MachineConfig::subscribable`,
  `sce_build::mesh::subscribable::SubscribableConfig` and `Audience`). A consumer that builds a `MachineConfig` by
  its fields writes `subscribable: None`.
- **`DeployError` gains three variants**: `InvalidSubscribable { machine, at: SubscribableAt, reason }`,
  `SubscribableAudienceNotOpen { machine, value, audience }` and `SubscribableNotDurable { machine }`, their
  codes `mesh/deploy-invalid-subscribable`, `mesh/deploy-subscribable-audience-not-open` and
  `mesh/deploy-subscribable-not-durable`. **`CodegenError` gains `SubscriptionsUnsupported { machine, backend,
  role: SubscriptionRole }`**, `mesh/codegen-subscriptions-unsupported`, which every backend answers for a
  machine that publishes a value or one an audience admits. A consumer that matches either enum exhaustively adds
  the arms.

## A subscription's bounds are the deployment's (ADR 0152, D8)

Landing: the commit that adds this section. No generated tree moves.

- **`MembersConfig` gains `max_subscriptions: Option<u32>`**, written exactly on an open machine an audience of a
  `subscribable:` admits. A consumer that builds a `MembersConfig` by its fields writes `max_subscriptions: None`;
  one that serializes it sees the field only where it is written.
- **`SubscribableConfig` gains `tombstones`, `tombstone_retention_ms` and `max_viewers`**, each an `Option`
  that the deployment's reading refuses `None` for where the bound is owed.

## A subscription is signed, its value is the document's, and its cursors fit a body (ADR 0152, D1, D3, D4 and D9)

Landing: the commit that adds this section. No generated tree moves.

- **`DeployError` gains `SubscribableUnsigned(Box<SubscribableUnsignedPayload>)`**, whose payload holds
  `machine, binding, field, publisher, value, reason`, `mesh/deploy-subscribable-unsigned`. **`CodegenError` gains
  `SubscribableMismatch { machine, value, reason }` and
  `SubscribableCursorsExceedBody(Box<SubscribableCursorsExceedBodyPayload>)`**, whose payload holds
  `machine, value, audience, binding, reason`, `mesh/codegen-subscribable-mismatch` and
  `mesh/codegen-subscribable-cursors-exceed-body`. Each payload is boxed so the enum stays under clippy's
  `result_large_err` threshold. A consumer that matches either enum exhaustively adds the arms.
- **`ResolvedView` gains `key: Vec<String>`**, the columns of a row that key the view's rows. A consumer that builds
  one by its fields writes the result's key.

## A Mesh envelope's patterns 10 to 13 are a subscription's (ADR 0152, D4)

Landing: the commit that adds this section. The generated Mesh trees (mesh-rust, mesh-kotlin, mesh-swift, mesh-cpp)
and the Swift static-datamodel tree move with `stdlib/mesh/pattern_kind.scxml`.

- **`PatternKind` gains `valueSubscribe` (10), `valueReset` (11), `valueChange` (12) and `valueEnd` (13)**, which a
  decode refused before as values no variant declared. A consumer that matches the enum exhaustively adds the arms;
  one that tested a refusal with 10 to 13 tests it with 0, which no variant declares. The hand-written C++
  `SCE::Mesh::PatternKind` leaves them out, as it leaves out 22, and `dispatchEnvelope` drops one.
- **New standard documents** `value_subscribe`, `value_reset`, `value_page`, `value_change`, `value_end` and
  `value_end_reason` under `stdlib/mesh` generate a module, a class or a file each in the Rust, Kotlin and Swift
  Mesh trees. A unit's moves and a page's rows are each one byte string of the deterministic CBOR array they hold,
  so no record holds a list of byte strings at their bound.
- **The Rust, Kotlin and Swift routers drop an envelope of one of the four** before its engine, as they drop a
  `causalVector` on a binding that is not causal.

## A view with parameters is not subscribed (ADR 0194, D10)

Landing: the commit that adds this section. No generated tree moves.

- **`CodegenError` gains `ParameterizedViewSubscribed { machine, value, view }`**,
  `view/parameterized-view-subscribed` at the `mesh-codegen` stage: a `subscribable:` value that names a variable
  holding a view with parameters. A consumer that matches the enum exhaustively adds the arm.
- **`ResolvedView` gains `parameters: bool`**, whether the view declares parameters. A consumer that builds one by its
  fields writes it.

## Four standard walks do less work, and two take a work struct on C11 (ADR 0082 §7)

Landing: the commits that add this section. `sce:std/acl/acl_granted`, `sce:std/sync/changes_apply`,
`sce:std/merge/undo_field_plan` and `sce:std/merge/merkle_prune` answer as their earlier bodies did, in less time.

- **C11 `undo_field_plan` and `merkle_prune` take `<symbol>_work_t *` after their destination**, as the section above
  states: `undo_field_plan_work_t` holds the batch's writes (256 records), `merkle_prune_work_t` where each of a
  digest's depths begins (32 `uint32_t`). Every other lane's signature is the one it was.
- **`merkle_prune` judges its whole list before it keeps a node.** A list that is no digest fails `precondition`
  wherever it breaks the order; the earlier body failed `capacity-exceeded` instead when more than `merge_digest` nodes
  it kept stood before the break, a failure of its own buffer and not of the list. A digest of any length whose kept
  nodes fit `merge_digest` is pruned.
## A peer table carries the values a machine publishes and subscribes to (ADR 0152, D1, D6 and D8)

Landing: the commit that adds this section. The generated Rust peer tables move: each pool's `Sessions` writes
`subscribable: &[]`, each open peer's `Members` writes `max_subscriptions`, and each dialing `https` link writes
`subscribed: &[]` where no subscription is declared.

- **`sce_rust_mesh::peers::Sessions` gains `subscribable: &'static [Subscribable]`, `Members` gains
  `max_subscriptions: u32`, and `PeerLink::HttpsDial` gains `subscribed: &'static [Subscribed]`.** A consumer
  that builds one by its fields writes the empty list, or `0`; one that destructures `HttpsDial` names the field or
  writes `..`.
- **`CodegenError` gains `SubscribedValueUnserved { machine, value, reason }`**,
  `mesh/codegen-subscriptions-unsupported`: a `subscribable:` value the Rust host core does not keep (a variable
  that holds a view, a published variable whose type is not a record's, a record the record codec cannot write).
  A consumer that matches the enum exhaustively adds the arm.
- **`MeshCodegenInputs` gains `values: &Values`**, what `mesh::subscribable::values` reads of a machine's
  subscriptions. A consumer that builds one by its fields passes `&Values::default()` for a machine that takes part
  in none.

## A pool writes the values its sessions publish (ADR 0152, D2 and D5)

Landing: the commit that adds this section. No generated tree moves.

- **`Pool::publishing` and `Pool::observed_publishing`** pool a machine whose sessions publish values, over a
  `sce_rust_session_store::PublishingStore` (a store that keeps subscriptions and changelogs, which every store of
  the crate is). **`PoolConfigError` gains `NoValues { machine }`**, what `Pool::new` and `Pool::with_members`
  answer for such a machine. A consumer that matches the enum exhaustively adds the arm.
- **`Pool::values`** gives the `sce_rust_mesh::values::PublishedValues` a server reads the changelogs from and is
  told of their changes by.
## A runtime stop is no panic in a release build (ADR 0219)

Landing: the commits that add this section. Generated trees move for the last bullet alone.

- **Nothing stops compiling.** Each stop of the Rust runtime for a fact no type states panics only where debug
  assertions are on. The stops are the proven index read, the proven append, the proven division and remainder, a
  counted or lawful walk that breaks its count or its law, a walked run that hands other bytes than its length, and
  `Measured::write_into` with a window or a source that changed. A build without debug assertions aborts the
  process with `std` and halts in place without it, so a release image reaches no panic from the runtime. A
  consumer whose panic handler recorded such a stop in a release image no longer reaches the handler from it. A test
  that expects the stop's panic runs with debug assertions.
- **`proven::div` and `proven::rem` take any `CheckedInt`.** They no longer ask `T` for `core::ops::Div` or
  `core::ops::Rem`, and they compute the checked quotient, so a zero divisor or `MIN / -1` takes the stop and not
  the operator's panic.
- **A proven read is one call.** `proven::at` and `proven::at_ref` call one out-of-line read for each element type,
  where each read used to be a copy of the test and the load. An image that counts inlined copies finds one body.
  Amended by the next section: the read is the build's to copy or call.
- **A generated Rust function is hinted `#[inline]` only where its body is no larger than its call.** An algorithm,
  a transform's output or a condition keeps the hint where it is a leaf whose body is one expression of at most
  three operations (an algorithm: one `<sce:return>`); every other one carries no attribute, and the compiler decides
  where it is called. Nothing stops compiling. A consumer that builds the generated code in another crate than its
  caller with no LTO now calls such a function where the hint let the compiler copy it; one that wants it copied
  there builds with LTO, which sees every call site.

## A proven read is the build's to copy, and Rust compares an index with a length in `usize` (ADR 0219, D7)

Landing: the commits that add this section. Generated Rust trees move.

- **Nothing stops compiling.** `proven::value_at` and `proven::element_at` carry `#[inline]` and no longer
  `#[inline(never)]`: whether a proven read is copied where it is read or called is the optimization level's to
  decide. Copied under a guard the generated Rust writes, its bounds test is the guard's and the optimizer removes
  it, so a loop over a slice reads each element with one load and no call of the stop. An image that counts
  inlined copies may find the read copied again at each read, each copy the load alone where its test is removed.
- **The generated Rust compares an unsigned index of at most 32 bits with a length in `usize`.** `i < len(a)` is
  `(i as usize) < a.len()` where it was `i < a.len() as u32`, and a `uint32` local that holds the length of a
  parameter nothing writes is read as the length where it is compared (`(i as usize) < k.len()` for `i < n`), the
  local then said to be unread on purpose (`let _ = &n;`) where nothing else reads it. The value of every
  comparison is the same. A consumer that regenerates its trees and compares them with committed ones finds these
  lines changed; a 64-bit or a signed index is spelled as before.

## The shared list rests in `refused` once a change is refused (ADR 0076)

Landing: the commits that add this section. `sce:std/shared/record_list` takes every event in a parent state,
`copy`, whose two states are `open`, where a change is staged and closed, and `refused`, which the list enters when
the change in hand is refused and leaves at the next `record_list.edit`, `record_list.clear` or
`record_list.retire`. Its handler of a failure no longer queues `record_list.close` again: the refusal is told as
`refused` is entered, so no chain of internal events returns to the handler.

- A saved state of the list, or a tree of sessions that holds one as a child, saved before this landing names the
  list's old shape and is refused at restore: the restore compares the shape's digest, and the list's moved
  (`sce-build/tests/fixtures/standard_saved_shapes.json`). A host that keeps such a state builds the copy again from
  its journal (`record_list.restore`, `record_list.recall`), as it builds a copy it lost.
- A host or a test that reads the list's current state reads `refused` after a refused change, until the next
  command, where it read `open`; the configuration holds `copy` above either. A C11 caller that names the states
  finds `RECORD_LIST_STATE_COPY` and `RECORD_LIST_STATE_REFUSED` beside `RECORD_LIST_STATE_OPEN`.
- What the list sends, to its host, its parent and its peers, and in what order, is unchanged, and so is every
  count. The list raises `record_list.drop` for itself where it raised `record_list.close` from its handler. A
  generated tree's `source-hash` moves.
## A list an algorithm returns is held to its bound on every backend, and without `may-fail` answers no failure

Landing: the commits that add this section. The generated trees of `sce:std/mesh/causal_partner`,
`sce:std/mesh/ordering_prune` and `sce:std/sync/mailbox_ack`, of every algorithm that returns or builds a list, and
the conformance harnesses change. A consumer regenerates its forge code.

- **A Rust algorithm that returns `list<T>[N]` and declares no `may-fail` returns `()`**, where it returned
  `Result<(), CapacityExceeded>`: the build proves every append of its body within its bound, and the body reads
  each through `sce_forge_runtime::algorithm::proven::appended`, which stops only where the proof is broken. The
  three standard rules above are such algorithms. A call that hands on or unwraps the old `Result`
  (`ordering_prune(&pending, next, &mut out)?`, `.map_err(..)`) no longer compiles; call it as a statement,
  `ordering_prune(&pending, next, &mut out);`. The unit imports `BoundedList` alone, without `CapacityExceeded`.
- **The Rust mesh's `CausalLayer::next_partner` returns `Option<Replica>`**, where it returned
  `Result<Option<Replica>, AlgorithmError>`: the rule it steps cannot fail. Drop the `?` or the `.expect(..)`.
- **A C11 one returns `void`**, where it returned `bool`; a call tested in an `if` no longer compiles, so call it
  as a statement. The branch past the bound is `SCE_UNREACHED()`, and the file includes `sce/portability.h`.
- **Such a document is held to what a byte string's is.** An append of its body to a byte or a text buffer that the
  build cannot prove within the buffer's bound is refused (`algorithm/append-past-capacity`), as it is in an
  algorithm that returns a byte string: guard the append, widen the buffer, or declare `may-fail`.
- **A list append in a body that declares no `may-fail`, whatever the algorithm returns, is refused where the build
  cannot prove it within the list's bound** (`algorithm/append-past-capacity`), the output and each working list
  alike. Guard it by the list's length, state the bound of the list a parameter takes
  (`type="list<record:Slot>[256]"`), from which a walk over it is bounded, or declare `may-fail`.
- **A `may-fail` algorithm fails `capacity-exceeded` at the append one past a list's bound on C++, Go, Kotlin,
  Python and Swift**, where the list grew past it; Rust and C11 failed there already. A case that read a longer list
  on those backends now reads the failure, the same answer every backend gives. Their signatures do not change:
  each returns the list as it did, in its failure channel when the algorithm declares `may-fail`.
## A store reads the values of one session at one version (ADR 0152, D4)

Landing: the commit that adds this section. No generated tree moves.

- **`ValueStore` gains `owed_together`**, required: what the cursors of several changelogs of one session are owed,
  read in one transaction, with the last page of a reset caught up from its first page's version (`Owing`,
  `CaughtUp`). **`ValueStore::owed` becomes a provided method** over it. A store written outside this repository
  implements `owed_together` in place of `owed`, and runs the kit's
  `a_session_is_owed_at_one_version_and_a_last_page_is_caught_up`.

## A Rust server serves subscriptions and a Rust client carries them (ADR 0152, D3 to D7 and D9)

Landing: the commits that add this section and the server and client it names. No generated tree moves: the
peer tables already carry `subscribable` and `subscribed`.

- **`mesh/codegen-subscriptions-unsupported` is no longer answered for Rust.** A machine that publishes values,
  or whose instances may subscribe to them, is generated for Rust; every other backend still refuses it, with a
  message that names the Rust host core as the one that serves it. A consumer that matched the old message text
  reads the code instead.
- **`HttpsServer::keep_subscriptions(values, machine)`** gives the server the values a publishing pool keeps
  (`Pool::values`). A server not given them answers no subscription, and one that does not sign answers each
  `notSigned`.
- **`LinkEvent` gains `Notified(peer, value, data)` and `Unsubscribed(peer, value, why)`**, which
  `link::deliver` hands to `Endpoint::peer_notified` and `Endpoint::peer_unsubscribed`: the machine is given
  `field.notify.<value>`, and an end it did not ask for as row 2. A consumer that matches the enum exhaustively
  adds the arms.
- **`Transport` gains `subscribe(peer, ask: &ValueAsk)`**, provided, answering `None`: a transport that does
  not carry a subscription leaves the endpoint to send the subscribe as any event, as before. `ValueAsk` is
  `endpoint::ValueAsk`.
- **`ClientSettings` gains `subscribed: Vec<Subscribed>`**, empty from `ClientSettings::new` and the link's
  list from `ClientSettings::from_peer`. A consumer that builds one by its fields writes `Vec::new()` or
  `..ClientSettings::new(..)`.
- **`values::holding`** is what a client holds of each value it subscribes to (D7), public for a shell of another
  platform; the browser shell subscribes to nothing, since a page is no instance of an open machine.
- **What a client holds is kept by the checkpoint** (D7). `LinkEvent` gains `ValuesHeld(peer, Holding)`, told
  after each step that moved what the client holds, which `link::deliver` hands to
  `Endpoint::peer_values_held`; the endpoint's section of the checkpoint gains `values`, written only by a machine
  that subscribes, so every other checkpoint is the text it was (schema `sce-mesh-checkpoint` v1 gains the optional
  member). `ClientSettings` gains `values: Holding`, empty from `ClientSettings::new` and `from_peer`: a host that
  restores a machine gives the link it starts `endpoint.values_held(peer).cloned().unwrap_or_default()`, or the
  restored machine, which does not subscribe again, holds no subscription. A consumer that matches `LinkEvent`
  exhaustively adds the arm; one that keeps checkpoints elsewhere keeps the new member with them.

## A record of a cost past its budget carries no `actual` (ADR 0169, D2 item 5)

Landing: the commit that adds this section. No generated tree moves.

- **`obligation/cost-over-budget` no longer carries `actual`.** Its value was the cost SCE computed at the
  build's limits, which the document does not hold, so a consumer that looked for it there found nothing;
  SCE_ERROR_CONTRACT.md section 2.1 gives `actual` only to a value the document spells. The message still gives
  the value, and `sce-codegen --error-format=json formal costs` lists it. The record's `id` is unchanged.
## A Rust sink's table holds only the writes a sink may write for itself (`SceSinkExt`, ADR 0061 and 0198)

Landing: the commits that add this section. A Rust codec that holds a `quic-varint` field moves when it is
regenerated; every other generated tree is the text it was.

- **The fixed-width writes (`write_u16_le`, `write_u16_be`, `write_u32_le`, `write_u32_be`, `write_u64_le`,
  `write_u64_be`) and the QUIC widths (`write_quic_varint_u8` to `write_quic_varint_u64`) are `SceSinkExt`'s**, a
  trait every `SceSink` has, `dyn SceSink` among them. A call of one fails with `E0599` ("items from traits can
  only be used if the trait is in scope") until its module adds `use sce_forge_runtime::codec::SceSinkExt;`. The
  call itself is written as before. A module that imports only `SceSink` and calls none of them changes nothing.
- **An implementor of `SceSink` that wrote one of them for itself** fails with `E0407` ("method is not a member of
  trait `SceSink`"): delete it. The write it gets is one `write_bytes` of the integer's bytes, or one
  `write_quic_varint_inner` of the value, which a sink may still write for itself, as it may `write_bytes`,
  `write_u8`, `write_vle_inner` and `write_vle_u16` to `write_vle_u64`.
- **A regenerated Rust codec writes a `quic-varint` field with `write_quic_varint_inner`**, the value widened to
  `u64`, and imports nothing new. A `dyn SceSink` table holds eight methods, where it held eighteen; `SliceSink`
  and `WindowSink` write a fixed-width integer by `write_bytes`, the same bytes.

## A Rust sink object writes a VLE by `write_vle_inner`; the runtime has one ZInt encoding (ADR 0138, 0061)

Landing: the commit that adds this section. No generated tree moves, and no byte a codec writes or reads.

- **`write_vle_u16`, `write_vle_u32` and `write_vle_u64` ask for `Self: Sized`**, so a `dyn SceSink` has none of
  them. A call of one on a sink object fails with "the `write_vle_u16` method cannot be invoked on a trait object":
  write `write_vle_inner(u64::from(v), 16)` (32, 64) instead, the same bytes. A call on a sink of a known type, a
  generic `K: SceSink` among them, is written as before; a generic `K: SceSink + ?Sized` that calls a width drops
  `?Sized` or calls `write_vle_inner`.
- **`codec::encode_zint(&mut out, v)`** writes the ZInt of `v` into a `[u8; codec::ZINT_MAX_BYTES]` and answers its
  length: the one encoding every sink's VLE write runs. A consumer that encoded a ZInt by hand calls it. The width a
  field is written at does not move its bytes; `vle_len(value, max_bits)` and `vle_width` answer that length.
- **The feature `optimize-for-size`** of `sce-forge-runtime` builds the smaller form of each runtime body that has a
  smaller and a faster one: a ZInt decoded by one loop, and a bounded sink storing only a one-byte VLE in line. An
  image built for its size turns it on; the bytes and refusals are those of the default form.

## A printed C11 codec's readers are `{codec}_field_<member>`, and its walks `{codec}_walk_<list>` (ADR 0081 step 4)

Landing: the commit that adds this section; every C11 tree is regenerated after it. No byte a codec writes or reads
moves.

- **The value's readers are renamed.** The function of `{codec}_source_t` that `{codec}_value_source()` puts in the
  table for a member of `{codec}_t` (an element, a group, the variant's arm `body`) was `{codec}_value_<member>`
  and is `{codec}_field_<member>`; the walk of a list the value holds was `{codec}_value_<list>_begin` and `_next`
  and is `{codec}_walk_<list>_begin` and `_next` (a list of a group: `{codec}_walk_<group>_..._<list>`). A call of
  an old name fails with an implicit declaration: write the new one. `{codec}_value_source`, the table, keeps its
  name, and so do the table's members, which are the members' own names.
- **A field may be named as a function of the codec.** A field `source` gave its reader the table's name, and the
  header declared `{codec}_value_source` twice; it is now read by `{codec}_field_source`. A name of yours that
  collides with `{codec}_field_<member>` or `{codec}_walk_<list>_begin` now collides with the header, as a name
  that collided with the old ones did.
## A chain's scan is handed its site beside its table (ADR 0225, D3)

Landing: the commit that adds this section. Every generated Rust codec with a chain its view scans, or a chain its
table states, moves when it is regenerated.

- **`ChainScanTable::new(chain, carrier)`** takes no `ChainSite`, and `ChainScanTable::site` is gone: a scan
  table is a value of the chain's rule alone, so two chains of one rule may hold one. A consumer that built one
  drops its first argument.
- **`walk_chain_with` takes the site after the rule**: `walk_chain_with::<W, H, A, K>(reader, rule, site, hook,
  scan, judge)`. The site is the one a hook is shown each entry at, as it was the table's.
- **`table::Form::Chain` gains `site: &'static ChainSite`**, the site its entries are shown at, which a table's
  row names where the scan table named it before. A consumer that matches the form by its fields adds `..` or the
  field.

## A codec's parts hold a least value the build decides (ADR 0180, amendment of 2026-12-13)

Landing: the commit that adds this section. Every generated Rust codec whose encode cannot refuse and whose parts
the build can state as a constant gains an item when it is regenerated. No item moves.

- **`{Codec}Parts::VACANT`** is the least value of the parts, an associated constant: every number zero, every
  gated element absent, every list, byte string and text empty, each body its own `VACANT`, and an arm whose body
  has one (the arm a value made by default holds first; a default arm with the least tag it admits last). A writer
  that stages a chain's entries in an array fills the slots no entry is stored in with it, with no call and no clone:
  `[ExtEntryParts::VACANT; N]`. A consumer that wrote a slot value of its own, or built one through
  `{Codec}UnknownTag::new` and `{Codec}DefaultArm::new` at run time, uses the constant.
- **Where there is none.** A codec whose encode can refuse, or whose parts hold an enumerated number, a group, a list
  or a byte string of a fewest above none, a list held to a law, a chain placed by identity, or a body or arm with no
  least value, prints none.
- **`Bounded::empty()`** is one constant for each run a codec's parts lend: entries (`FrameSlice`), bytes
  (`FrameRun`) and text (`FrameText`), through the runtime's `EmptyRun`. It was a run of entries alone.
- **A list held to its law** (ADR 0065 §6 R8) is still made by `Lawful::new`, which checks it: what its entries say
  is read off their values (ADR 0065, amendment of 2026-12-13).

## A cold write takes its sink, and a walked run's slices are written once for every sink (ADR 0228)

Landing: the commit that adds this section. No generated tree moves, and no byte a codec writes.

- **`cold::put_u8`, `put_vle`, `put_quic_varint`, `put_slice` and `put_run` take the sink itself**, generic over
  it (`K: SceSink + ?Sized`), where they took `&mut dyn SceSink<Error = E>`: a call that hands a sink of a known type
  or a sink object is written as before. A call that named the error (`put_u8::<CodecError>(..)`) names the sink or
  nothing. Each is one function out of line for each sink type an image writes into, and no sink is made a trait
  object by them, so an image whose codecs write no QUIC variable-length integer, no position and no fixed-width
  integer holds no sink's write of one.
- **A walked run's slices are written by one function for every sink**, `sce_forge_runtime::bounded::write_walked`,
  generic over nothing, which `bounded::write_walked_into::<K>` calls once it has presented the sink
  (`table::ErasedSink`). A consumer that reads the worst-case stack of its images states three pairs where it stated
  two: `write_walked` reaches each `<W as sce_forge_runtime::table::layout::RunWalk>::each`, each of those reaches
  `write_walked::{closure#0}`, and the closure reaches each
  `<.. as sce_forge_runtime::codec::ByteSink>::put_bytes` of the image: each sink's presentation
  (`<sce_forge_runtime::table::entry::ErasedSink<K> as ..>`), which calls the sink's own `write_bytes`, and, in an
  image that writes a table, the table encoder's count of its first pass. The table encoder calls the same slot from
  its own body, so a reading rooted at a table's encode states that call to the same callees. `scripts/codec_frame_probe.sh` states them for
  `tools/mcu_stack/worst_case_stack.py` (`--dyn`).
- **`table::ErasedSink` keeps the first error its sink refused with and refuses every write after it** without
  handing it to the sink. An encode answers what it answered: the sink's error of the first write it refused, after
  which it was handed nothing.
- **The one encoder of every table writes through that one slot** (ADR 0228 D5, amending ADR 0180 D3), where it wrote
  through `&mut dyn SceSink<Error = CodecError>`: a ZInt and a QUIC variable-length integer are encoded where the
  encoder writes them and handed to the sink's `write_bytes`, so an image that writes a table holds no sink's write of
  a QUIC variable-length integer, a position or a VLE for it, and the encodings once each. The bytes are the same: a
  sink's own `write_vle_inner` and `write_quic_varint_inner` write the encoding the provided methods hand
  `write_bytes`, and a table's encode now calls `write_bytes` with it. A sink that writes a number in a way of its own
  is not asked to by a table's encode.
- **`sce_forge_runtime::table::ErasedSink` is no longer public, and is no `SceSink`.** No generated code names it; a
  caller hands `table::write`, `write_total` and the other entry points its own sink, as before. A consumer that named
  the type drops the name and hands its sink to the entry point.

## A build may cross an arm it leaves out (ADR 0072, amendment of 2026-12-15)

Landing: the commits that add this section. No generated tree moves: a codec changes only where its document adds
`unbuilt="cross"` to an arm.

- **A variant that crosses an arm has one more alternative, `Crossed`, in every build**, in its value, its view, its
  parts and the `Lent` and owned forms: a `match` over one of them adds an arm for it. It holds
  `sce_forge_runtime::cross::Crossed<T, B>`, the tag (`tag()`) and the body's bytes as the frame holds them
  (`body()`), and only a decode and `Default` make one. A build with the arm's feature never decodes it.
- **A dispatch's visitor of such a codec answers `crossed(arm)`**, a required method, beside one per arm: a frame of
  a crossed arm is a value of the build and not a refusal.
- **A batch's records of such a codec hold a `Crossed` record**, read past when it is handed out.
- **A storage profile of such a codec holds bytes at `{Codec}CrossedArmField`** of the capacity of the largest frame
  of a crossed body; a crossed body with no largest frame is held as a byte string of the codec with no bound is.
- **The codec is printed, not read by a table** (ADR 0180).
- C11, C++ and Swift refuse such a codec by name (`generate/unsupported`) until their printers print the crossing.
## A C11 read judges a chain by the set its reader names (ADR 0229)

Landing: the commit that adds this section. Every C11 header of a codec whose chain states which entries it admits,
which the C11 backend refused before, is now generated; every other C11 header gains no item. No byte a codec writes
or reads moves, and `<codec>_decode` reads every frame it read.

- **`sce_forge_cursor_t` gains `admission`**, the admission of a participant's read, which
  `sce_forge_cursor_init` sets to `NULL`. A cursor written member by member, or by a positional initializer that
  stops at `pos`, is an observer's in C and C++ alike; start one from `sce_forge_cursor_init`. A cursor over a part
  of a frame a decode reads is made by `sce_forge_cursor_part(parent, data, len)`, which inherits the parent's.
- **`SCE_FORGE_CODEC_CHAIN_ENTRY_REFUSED` (29)** is a new status: a participant's read refused an entry of a chain. A
  `switch` over the statuses that names every value adds it.
- **A participant's read** is `<codec>_decode_admitting(cursor, out, set, refused)`: `set` is
  `<codec>_admission_<set>()` or `NULL` for the document's own rules, and `*refused` names the refused entry (its
  chain's site, its place, its identity, whole, its mark and why). A reader that judged a chain by hand after
  `<codec>_decode` calls it instead, and reads the entries it is shown with `<codec>_<chain>_shows` and the entry
  each kept identity names with `<codec>_kept_<keep>`.

## A C++ read judges a chain by the set its reader names (ADR 0229)

Landing: the commit that adds this section. Every C++ header of a codec whose chain states which entries it admits,
which the C++ backend refused before, is now generated; every other C++ header gains no member. No byte a codec writes
or reads moves, and `decode` reads every frame it read.

- **`::SCE::Forge::SceCursor` gains the admission of a participant's read**, `nullptr` from its constructor, read by
  `admission()` and set by `set_admission`. A cursor over a part of a frame a decode reads is made by
  `cursor.part(data, len)`, which carries the parent's; a decode that made one with the constructor now reads an
  observer's part of a participant's read.
- **`CodecError::ChainEntryRefused` (28)** is a new kind: a participant's read refused an entry of a chain. A
  `switch` over the kinds that names every value adds it.
- **A participant's read** is the static `decode_admitting(cursor, ..., admission_set, refused_entry)` of the codec's
  struct: `admission_set` is `&Codec::admission_<set>()` or `nullptr` for the document's own rules, and
  `*refused_entry` names the refused entry (its chain's site, its place, its identity, whole, its mark and why). A
  reader that judged a chain by hand after `decode` calls it instead, and reads the entries it is shown with
  `chain_entries_<chain>()` and `chain_shows_<chain>(entry)`, and the entry each kept identity names with
  `kept_<keep>()`.

## A Go read judges a chain by the set its reader names (ADR 0229)

Landing: the commit that adds this section. Every Go package of a codec whose chain states which entries it admits,
which the Go backend refused before, is now generated; every other Go package gains no item. No byte a codec writes
or reads moves, and `Decode<Codec>` reads every frame it read.

- **`codec.SceCursor` gains the admission of a participant's read**, nil from `codec.NewSceCursor`, read by
  `Admission()` and set by `SetAdmission`. A cursor over a part of a frame a decode reads is made by
  `cursor.Part(data)`, which carries the parent's; a decode that made one with `codec.NewSceCursor` now reads an
  observer's part of a participant's read.
- **`codec.ErrChainEntryRefused`** is a new error: a participant's read refused an entry of a chain. A `switch`
  over the errors a decode answers that names every one adds it.
- **A participant's read** is `Decode<Codec>Admitting(cursor, ..., admissionSet, refusedEntry)` of the codec's
  package: `admissionSet` is `Admission<Set>()` or nil for the document's own rules, and `*refusedEntry` names the
  refused entry (its chain's site, its place, its identity, whole, its mark and why). A reader that judged a chain by
  hand after `Decode<Codec>` calls it instead, and reads the entries it is shown with the value's
  `ChainEntries<Chain>()` and `ChainShows<Chain>(entry)`, and the entry each kept identity names with
  `Kept<Keep>()`.

## A Kotlin read judges a chain by the set its reader names (ADR 0229)

Landing: the commit that adds this section. Every Kotlin file of a codec whose chain states which entries it admits,
which the Kotlin backend refused before, is now generated; every other Kotlin file gains no member. No byte a codec
writes or reads moves, and `decode` reads every frame it read.

- **`com.sce.forge.runtime.SceCursor` gains `admission`**, the admission of a participant's read, `null` from its
  constructor. A cursor over a part of a frame a decode reads is made by `cursor.part(bytes)`, which carries the
  parent's; a decode that made one with the constructor now reads an observer's part of a participant's read.
- **`CodecError.ChainEntryRefused`** is a new kind: a participant's read refused an entry of a chain. A `when` over
  the kinds that names every one, with no `else`, adds it.
- **A participant's read** is `decodeAdmitting(cursor, ..., admissionSet)` of the codec's companion: `admissionSet` is
  `Codec.admission<Set>` or `null` for the document's own rules, and the `Admitted` it answers holds the decode's
  `Decoded` and the refused entry (its chain's site, its place, its identity, whole, its mark and why). A reader that
  judged a chain by hand after `decode` calls it instead, and reads the entries it is shown with the value's
  `chainEntries<Chain>()` and `Codec.chainShows<Chain>(entry)`, and the entry each kept identity names with
  `kept<Keep>()`.

## A Swift read judges a chain by the set its reader names (ADR 0229)

Landing: the commit that adds this section. Every Swift file of a codec whose chain states which entries it admits,
which the Swift backend refused before, is now generated; every other Swift file gains no member. No byte a codec writes
or reads moves, and `decode` reads every frame it read.

- **`SceCursor` gains `admission`**, the admission of a participant's read, `nil` from its initializer, and
  `position`, now readable. A cursor over a part of a frame a decode reads is made by `cursor.part(bytes)`, which
  carries the parent's; a decode that made one with the initializer now reads an observer's part of a participant's
  read.
- **`CodecError.chainEntryRefused`** is a new case: a participant's read refused an entry of a chain. A `switch` over
  the cases that names every one, with no `default`, adds it.
- **A participant's read** is the static `decodeAdmitting(&cursor, ..., admissionSet:, refusedEntry:)` of the codec's
  struct: `admissionSet` is `Codec.admission<Set>` or `nil` for the document's own rules, and `refusedEntry` is the
  entry the read refused (its chain's site, its place, its identity, whole, its mark and why), `nil` where it refused
  none. A reader that judged a chain by hand after `decode` calls it instead, and reads the entries it is shown with
  the value's `chainEntries<Chain>()` and `Codec.chainShows<Chain>(_:)`, and the entry each kept identity names with
  `kept<Keep>()`.

## A Python read judges a chain by the set its reader names (ADR 0229)

Landing: the commit that adds this section. Every Python module of a codec whose chain states which entries it admits,
which the Python backend refused before, is now generated; every other module gains no member. No byte a codec writes
or reads moves, and `decode` reads every frame it read.

- **`SceCursor` gains `admission`**, the set a participant's read judges by, `None` from its constructor, and `part`
  and `since`. A cursor over a part of a frame a decode reads is made by `cursor.part(buf)`, which carries the
  parent's; a decode that made one with the constructor now reads an observer's part of a participant's read.
- **`ChainEntryRefused`** is a new subclass of `CodecError` in `sce_forge_runtime.codec`: a participant's read
  refused an entry of a chain, and its `entry` is that entry (`sce_forge_runtime.admission.RefusedEntry`). A handler
  of `CodecError` catches it as it catches every refusal.
- **A participant's read** is the class method `decode_admitting(cursor, ..., admission_set=None)` of the codec's
  class: `admission_set` is the module's `ADMISSION_<SET>`, or `None` for the document's own rules, and the entry the
  read refused (its chain's site, its place, its identity, whole, its mark and why) is the `entry` of the
  `ChainEntryRefused` it raises. A reader that judged a chain by hand after `decode` calls it instead, and reads the
  entries it is shown with the value's `chain_entries_<chain>()` and the module's `chain_shows_<chain>(entry)`, and
  the entry each kept identity names with `kept_<keep>()`.

## A Rust chain's admission is numbers where its identities allow (ADR 0229, D8)

Landing: the commit that adds this section. No byte a codec reads or writes moves, and no verdict of a chain's
admission. A generated Rust codec whose view its table reads names `kept` in its chain's row when it is
regenerated; every other generated codec prints what it printed.

- **`table::Form::Chain` gains `kept: &'static [KeptEntry]`**, the places a view its table reads keeps the
  entries of known identities in, which `ChainAdmit::keeping` held before; `ChainAdmit::keeping` is gone. A
  consumer that builds a row by hand moves the places from its admission to the row, `&[]` where it keeps none.
- **`ChainAdmit::new` takes the mandatory flag as one bit** (`Span::range(bit, 1)`), as a generated codec states
  it, and **`ChainRules::reserving` a range of contiguous bits**; **`ChainRules::reading` refuses a body that
  starts past the 255th byte of its entry**. Each is refused where the constant is made.
- **`ChainAdmit::knows` is a `const fn`.**

## A Rust set prints an admission that reads a body once (ADR 0229, D9)

Landing: the commit that adds this section. No byte a codec reads or writes moves, and no verdict of a chain's
admission. A generated Rust set whose chains state alike an admission that reads a body by a codec moves when it is
regenerated; every other set prints what it printed.

- **The set's module of shared bodies holds such an admission**, `CHAIN_ADMIT_<digest>`, with its rules and the
  read of each body, where each chain that states it printed its own `<CODEC>_<CHAIN>_ADMIT`, `<CODEC>_<CHAIN>_RULES`
  and `read_<codec>_<chain>_body_<id>`. A consumer whose set shared no item before compiles `shared_bodies.rs`
  beside its codec modules, under no codec's feature, as it does for every item of it (ADR 0225, D6).

## An algorithm evaluated at build is a `const fn`, and the runtime's integer helpers are named by their width (ADR 0231)

Landing: the commits that add this section. Every generated Rust algorithm and machine moves: its calls of the
runtime's integer helpers are spelled again, whether or not it is evaluated at build.

- **An algorithm whose signature states `evaluated-at-build="true"` is a `pub const fn`** in Rust, which a constant
  calls: `const TABLE: u32 = build_checksum(&DATA);`. A constant that takes the value of a failed call, a `match`
  whose `Err` arm panics, is a compile error, as a proven fact found broken is. Mark each algorithm the consumer's
  constants call, and each algorithm it calls, and regenerate. A body that holds what no constant evaluates is
  refused by name (`generate/unsupported-feature` or `expression/unsupported-construct`, naming the construct and
  ADR 0231 D5); change the document where it says. Other backends print the algorithm as before.
- **The helpers are one `const fn` for each width.** A hand-written call moves:
  `sce_forge_runtime::algorithm::proven::add::<u32>(a, b)` is `proven::u32::add(a, b)`, and so for `sub`, `mul`,
  `div`, `rem`, `neg`, `shl` and `shr` (a proven shift's count is the `u32` number of places);
  `algorithm::add::<u32>(a, b)?` is `algorithm::checked::u32::add(a, b)?`, and so for every checked operation;
  `algorithm::narrow::<u8, u32>(n)?` is `checked::u8::narrow(n as i128)?`; a checked shift's count is an `i128`.
- **`proven::at`, `proven::at_ref`, `checked::at` and `checked::at_ref` take the index as an `i128`:**
  `proven::at(xs, i as i128)`. `algorithm::at` and `algorithm::at_ref` still take an index of any integer type.
- **`CheckedInt` and `ShiftInt` are gone.** A bound of a consumer's own generic function on either names the width
  instead.
- **A release build of the runtime with `std` panics at a broken proof**, where it aborted the process; a
  `panic = "abort"` profile aborts as before. A build without `std` halts in place, as before.

## A Rust codec writes a consumer's own value where it lies (ADR 0232)

Landing: the commits that add this section. A codec that states nothing new prints the same Rust as before, and its
bytes on the wire do not change.

- **`sce:source="in-place"` on a codec's root** makes its writer read the codec's source where it lies: implement
  `{Codec}Source` (and `{Codec}EnvelopeSource` for a codec with a variant) for the consumer's own type and hand it to
  the writer, the arm entries (`encode_{arm}`, `write_{arm}`, `count_{arm}`) included. No `{Codec}Parts` value is
  built, and the count is the same writer's. Every codec an in-place codec holds states it too, an in-place codec is
  never read by a table, and the C11, C++, Go, Kotlin, Swift and Python backends refuse it by name until their
  lowering lands. `sce:source="parts"`, the default, is the form every existing document has.
- **A chain placed by identity is a source of its own**, `{Codec}{Chain}Source`: one accessor for each identity the
  chain knows, named by its `keep`, giving the entry or none; `forwarded`; and `entries`, the walk the writer
  writes, provided. `{Codec}{Chain}Placed` implements it, so code that builds the placed parts compiles as before.
- **`sce_forge_runtime::PlacedEntries<'s, T, K>` is an alias** of the new `PlacedWalk<&'s T, core::slice::Iter<'s, T>,
  K>`, and `placed_walk(known, forwarded)` walks the places of any source. Code that names `PlacedEntries` as a
  type compiles unchanged; an `impl` a consumer wrote for `PlacedEntries` names `PlacedWalk` now.

## A machine's ask to close an instance is `sce_link_close_ask_t` in C (ADR 0233)

Landing: the commit that adds this section. Nothing changes on the wire or in what a machine does.

- **`sce/link_table.h` names the ask `sce_link_close_ask_t`**, and the reason it carries
  `sce_link_close_ask_reason`: the type of a C11 machine's `<alias>_asked` member. Its constants
  (`SCE_LINK_UNASKED`, `SCE_LINK_ASKED`, `SCE_LINK_DISCARDED`) keep their names. `sce_link_ask_t` is again only
  what a stream's reader asks its stream for (`sce/forge/link_stream.h`); the two had one name, so a translation
  unit that included both headers, as a C++ machine of a stream link does, did not compile. Code that named the
  machine's ask renames it.
## A C++ machine is saved through its saved unit (ADR 0236, D3 and D4)

Landing: the commit that adds this section. A machine's behaviour does not change, and neither does a byte of what a
saved state holds; the API a host calls to save and restore a machine moves to a header of its own.

- **Every C++ statechart writes a third file, `<stem>_sm_saved.h`,** beside `<stem>_sm.h` and `<stem>_sm.inl`. A
  build that lists the generated files by hand adds it; a CMake build that generates through `sce_add_state_machine`
  declares it already.
- **A host that saves or restores a machine includes `<stem>_sm_saved.h`,** in place of or beside `<stem>_sm.h`.
  `saveAt`, `save`, `judge`, `restoreAt` and `restore` keep their signatures; the machine's header declares
  them and the saved unit defines them, so a call compiled without the saved unit is refused at the link. The saved
  form of each record, enum and union the machine declares (`<Type>ToSaved`, `<Type>FromSaved`) and the format-2
  constants (`SAVED_SHAPE_FORMAT2`, `SAVED_SHAPE_FORMAT2_REVISED`, `SAVED_ENUM_KEYS`) move there too.
- **A host whose build sets a machine's trace port** (`<NAME>_TRACE_PORT` or `SCE_TRACE_PORT`) includes the saved
  unit of each machine with a datamodel it saves, since what a run trace says of the variables is written by it.
- **A host that neither saves nor traces includes nothing new,** and its translation units no longer include
  `saved/SavedEngine.h` or `saved/SavedValues.h` through the machine.
- **A machine that consults no script engine no longer includes `scripting/IScriptEngine.h`;** it declares
  `SCE::IScriptEngine` alone. A host that names the script engine's members includes the header itself.

## A C++ text and answer table are held in `std::array` (ADR 0236, D1)

Landing: the commit that adds this section. No value changes; the C++ type that holds a schema's text does.

- **`JSON_SCHEMA` of a C++ event-schema or union unit is a `std::array<char, N>`,** whose last element is the zero
  that ends the text, in place of `char JSON_SCHEMA[]`. Code that passed it where a `const char *` is taken writes
  `JSON_SCHEMA.data()`; `sizeof(JSON_SCHEMA)` and `std::size(JSON_SCHEMA)` still count the zero.
- **A machine's `ANSWER_SCHEMAS` is a `std::array<::SCE::AnswerSchema, N>`,** and each `ANSWER_SCHEMA_JSON_<i>` and
  `ANSWER_SCHEMA_GBNF_<i>` a `std::array<char, N>`. A host that reads the table through `std::begin` and `std::end`,
  or by a range-for, changes nothing; one that took `ANSWER_SCHEMAS` as a pointer writes `ANSWER_SCHEMAS.data()`
  and `ANSWER_SCHEMAS.size()`.

## A C++ machine's own files hold the rule set (ADR 0236, D1)

Landing: the commit that adds this section. No value a machine holds, saves or answers changes.

- **`savedShape()` returns the shape by value,** built each time it is called, in place of a reference to a static
  one. Code that bound it to `const auto &` keeps working; code that kept its address keeps the value instead.
- **A child's `InvokeParams` is `<Machine>InvokeParams`,** a struct of the machine's namespace that the policy names
  as `InvokeParams`, so `Policy::InvokeParams` still names it.
- **A policy's `bindSessionId` is no `const` member,** and its `getDocumentOrder` returns `std::int32_t`.

## A C++ machine is its header and its saved unit (ADR 0236, D1)

Landing: the commit that adds this section. A machine's behaviour and what it saves do not change; the file that held
its policy's methods does.

- **No C++ statechart writes `<stem>_sm.inl` any more.** The policy's methods, which the header included from it
  inside the policy's class body, are written in that class body in `<stem>_sm.h`, since no file is included into a
  class body. A machine is `<stem>_sm.h` and `<stem>_sm_saved.h`.
- **A build that lists the generated files by hand drops `<stem>_sm.inl`,** from its outputs, its byproducts and any
  install or copy rule. A CMake build that generates through `sce_add_state_machine` or the other functions of
  `SCECodegen.cmake` takes the files the generator plans and changes nothing.
- **A tool that read a machine's code from the `.inl`** reads `<stem>_sm.h`, which now holds it all.
- **A diagnostic in the header after the policy's methods** is reported at the document's line the last of them names
  (`#line`), as one in the `.inl` after a method's marker was.

## A C++ machine that saves nothing reaches no saved-state and no script header (ADR 0236, D3 and D4)

Landing: the commit that adds this section. No value a machine holds, saves, traces or sends changes; the headers that
hold four helpers do.

- **The session id is `SCE::SessionId` in `common/SessionId.h`,** in place of `SCE::Saved::SessionId` in
  `saved/SessionId.h`: `draw`, `isNmtoken` and `refusalOf` keep their signatures. Code that named the old header or
  namespace names the new ones.
- **A policy written by hand that says the data a traced step carried** declares
  `std::optional<std::string> traceEventData(Event, const std::string &data) const` in place of
  `bool tracesEventData(Event) const`, and writes the data with `SCE::Core::saidData` of `core/TraceData.h`, which
  `core/TracePort.h` no longer includes. A generated machine declares it itself.
- **`ScriptResultUtils::scalarText` is `SCE::ValueText::scalar` in `common/ValueText.h`,** beside `SCE::ValueText::of`,
  which `ScriptResultUtils::valueText` calls.
- **`emitContentLiteral` and `collectParams` are members of `SCE::DoneDataValues` in `common/DoneDataValues.h`,** the base
  of `DoneDataHelper`, so `DoneDataHelper::emitContentLiteral` still names them.
- **A host that includes a machine's header and neither saves nor traces** compiles no header of `saved/` or
  `scripting/` through it; one that used such a header without including it includes it itself.

## A C++ test-vector sidecar hands each failed row to its caller (ADR 0236, D5)

Landing: the commit that adds this section. Every row is run as before; what a sidecar declares and how a failed row
is said change.

- **A C++ `<stem>_test.h` declares `template <typename Report> std::uint32_t
  SCE::Generated::TestVectors::<stem>(Report &report)`** in place of `static inline int test_vector_<stem>()` in the
  global namespace, and returns the count of rows that failed.
- **The sidecar writes no text.** A row whose value is not the one it states calls
  `report.differs(line, actual, expected)`, the two values in the algorithm's return type; a `may-fail` row whose call
  failed calls `report.failed(line, error)` with the `SCE::Forge` contract it broke; `line` is the row's line in its
  document. A test build that called `test_vector_<stem>()` passes an object with those two members, which writes the
  failure as it chooses.

## A C++ statechart names a unit it imports by its path (ADR 0174; ADR 0236, order of work step 5)

Landing: the commit that adds this section. A machine generated without `--extern` is generated as before.

- **`generate -l cpp --extern <document>=<header>` is taken for a statechart.** Each `#include` of the unit of a
  document named names the header, a `--with-imports` run writes no copy of the unit, and the units the run does
  write (an algorithm the machine calls) name the same header. `check -l cpp` takes the mapping as `generate` does.
- **The machine's header holds each such unit to the document it read**: after its last `#include` it writes
  `static_assert(SCE_DOCUMENT_DIGEST_<NAME> == 0x...ULL, "...")`, so a header generated from another revision of the
  document does not compile, and the message names the document.
- **A statechart on any other lane is refused with `generate/unsupported-feature`** as before; the message now names
  the lane.
- **A library caller of `generator::generate_cpp_for_engine`** passes the units as its last argument,
  `&forge::extern_unit::ExternUnits::default()` for none; `emit_model_artifacts` reads them from the
  `externs` and `include_dirs` of its `ForgeCompileOptions`.
## A record's read may hand back the bytes it read (ADR 0130, amendment of 2026-12-17)

Landing: the commit that adds this section. No generated tree moves, and nothing a consumer compiles today changes.

- **`Record::read_spanned()` and `Record::read_spanned_with(hook)`** read a record of a batch as `read` and
  `read_with` do, and answer `Result<(View, &'f [u8]), CodecError>`: the view and the bytes the record occupies,
  borrowed from the batch, or the record's refusal and neither. Call them on the handle a `{Codec}Record` arm holds,
  as `read` is called. Code that kept a cursor of its own beside the reader to find a record's bytes, or that read
  such a record in the loop's frame to reach `consumed()`, reads it spanned inside the kind's own code instead.
- **A refused record is `Err`**, the same refusal `verdict()` then answers; a spanned read hands no view of it.
  `read` and `read_with` still hand back the view a refused read made, as before.
- **A record whose value is past a capacity is `Ok`**, with its bytes: it is read whole, and the capacity is the
  sequence's `verdict()` as before.
## A Rust view keeps and notes a chain's entries by the rank its admission reads (ADR 0225, D2, amendment of 2026-12-17)

Landing: the commit that adds this section. No byte a codec reads or writes changes, and no field of a view does;
the runtime's scan of a chain that generated code calls does.

- **`walk_chain_with` takes a `Kept<'n, E>` before its judge.** Regenerated codecs pass it already. Code that called
  the scan itself passes `Kept::nothing()` where it keeps nothing, or `Kept::new(slot_of, slots)`, with `slot_of` the
  table `ChainAdmit::by_rank::<N>(&[(identity, slot), ...])` makes in a constant.
- **`KeepByIdentity` is gone,** and so is `NO_SLOT`. A chain's entries kept by identity are kept by the scan through
  `Kept`; a rank no identity of the table names is `NO_PLACE`.
- **`Admits::admits` answers an `EntryAdmitted`,** whether the entry is shown and the rank of its identity, where it
  answered whether the entry is shown. `Admits` is sealed, so only code that read the answer changes:
  `admitted.shown`.
- **`ChainNotes::scanned(count, first)` is new;** a view whose gates ask for identities its admission knows makes its
  notes of the chain with it and declares no judge to note them.

## A Rust chain reads each known body by the runtime's one read at its codec's walk (ADR 0199, D4, amendment of 2026-12-17)

Landing: the commit that adds this section. No byte a codec reads or writes changes, and no verdict of an admission
does; the read a chain's rules name for each body does.

- **`read_body::<W>` is new.** It reads the view of the codec whose lists read their entries by the walk `W`
  (`{Codec}Walk`) and drops it, and it is a `BodyRead`. A `KnownBody` or a `SetBody` written by hand names
  `read_body::<codec_x::CodecXWalk>` where it named a function that read `CodecXView`.
- **Generated modules print no function that reads a body.** The private `read_<codec>_<chain>_body_<id>`,
  `read_<codec>_<chain>_body_<id>_by_<set>` and `read_chain_admit_<digest>_body_<id>` are gone; regenerated
  codecs name `read_body` in their place.
## A text in a codec's parts is the run of the texts a sender gathers it from (ADR 0180, amendment of 2026-12-17)

Landing: the commits that add this section. No frame changes: a text is written as the same bytes after the same
length, and a decode yields one text, as before. What a Rust sender hands the parts as a text changes.

- **A `string` field of `{Codec}Parts<'a>` is a `Bounded<FrameTextRun<'a>, MAX, MIN>`,** in place of
  `Text<'a, MAX, MIN>` (`Bounded<FrameText<'a>, ..>`), and `{Codec}Source` presents it so. `FrameTextRun::new` takes
  the texts a sender holds apart, a prefix and the rest of a key, say, as `&[FrameText<'a>]`, in order; the encode
  writes each where it lies, its length the bytes of all of them together.
- **A text of one piece** is `FrameTextRun::one(&text)`: a sender that filled a field with
  `Bounded::try_from("abc")` binds `let text = FrameText::new("abc");` and writes
  `Bounded::try_from(FrameTextRun::one(&text))`, or `Bounded::lent(&held)` from a `Text` it already holds.
- **The bound holds the pieces together, once.** `Bounded::new` answers `None`, and `Bounded::try_from` the
  `CodecError::LengthOutOfRange` a text of one piece is refused with, where the bytes of all the pieces lie outside
  the field's bound, however few each holds.
- **The form trait presents a text as `Bounded<impl TextRun, MAX, MIN>`,** in place of `Text<'_, MAX, MIN>`. A
  consumer's type that implements a source read in place (`sce:source="in-place"`) may keep returning `Text`, which is
  a `TextRun`, as a byte string's accessor may keep returning `Bytes` (rustc's `refining_impl_trait` warns that the
  impl's type is narrower than the trait's), or write `Bounded<impl TextRun, ..>` and return either form. Code that
  called `as_str()` on what the trait returns walks the run's slices (`RunWalk::each`), or compares it with
  `same_bytes`.
- **`Bounded::lent` is one function over both runs** (`LentRun`): a `Bytes` is lent as a `FrameRun` of one slice and
  a `Text` as a `FrameTextRun` of one text, by the type the field holds. A call that named the run's type,
  `Bounded::<FrameRun<'_>, N>::lent(..)`, compiles unchanged.
- **The other backends** print no parts and are unchanged.
## A codec narrows the values a frame holds in an element: `sce:range` and `sce:nonzero` (ADR 0100 §6)

Landing: the commit that adds this section. No document that narrows no value changes: its model, its
`--emit-ast`, its generated code and its bytes are as they were.

- **`sce:range="min..max"` on a `<data>` or an `<sce:field>` of an integer, or on an `<sce:flags>` carrier,** states
  the values a frame may hold in it: each end inclusive and written as every `sce:` integer is (decimal, `0x`, `0b`,
  negative on a signed type), either end left out where the field's own least or most value is meant.
  **`sce:nonzero="true"` on a byte string** (`sce:bit-size="tail"` or `"length-ref"`) states that it holds a byte
  that is not zero, which an empty one does not. The forge AST carries them as `range` (`{"min": .., "max": ..}`, an
  end left out absent) and `nonzero`, each absent where the attribute is.
- **The build refuses** a malformed range, one whose least end is past its most, an end outside the values the field
  holds, a range that admits every value, a range of an enum, a bool or a real, a range beside `sce:fixed` or beside a
  fixed flag of its carrier, and `sce:nonzero` on anything but such a byte string, as
  `validation/attribute-rule-violated`; and a rule on an element another declaration derives (a length, a count, a
  gate flag, a tag) as `codec/constraint-on-derived-element`. A codec that states a rule declares
  `sce:encode-may-fail="true"` (`codec/undeclared-encode-refusal`).
- **A decode refuses a frame that breaks a rule** where it reads the element, and an encode refuses such a value
  before its first byte: `CodecError::ValueOutOfRange` and `CodecError::BytesAllZero` on Rust, two new variants of
  the `#[non_exhaustive]` enum, so a match with a wildcard arm compiles as before.
  `sce_forge_runtime::codec::all_zero(&run)` is the test of a byte string both make. On C11 the statuses are
  `SCE_FORGE_CODEC_VALUE_OUT_OF_RANGE` (30) and `SCE_FORGE_CODEC_BYTES_ALL_ZERO` (31) of
  `sce_forge_codec_status_t`, after every status there was, and `sce_forge_all_zero(data, len)` is the test; a C11
  decode judges a byte string off the frame's bytes before it lends, copies or holds them, so a decode that holds
  them below a deployment's capacity refuses the same frames.
- **A link's refusal reasons name both** (`valueOutOfRange`, 11, and `bytesAllZero`, 12), so every reason after
  `fixedValueMismatch` is numbered two higher on every backend: a consumer that stores or compares a reason by its
  number regenerates and reads the new numbers.
- **The Rust and the C11 printer print a rule.** C11 prints one in a codec it prints from its plan, and refuses by
  name a codec whose plan it does not lower, a rule of an element a gate decides or a group holds among them. Every
  other backend refuses a codec that states one by name (`generate/unsupported-feature`), the field and the
  attribute named, and so is every document that imports it.

## A text may be the rest of its frame: `sce:type="string"` with `sce:bit-size="tail"` (ADR 0099, amendment of 2026-12-17)

Landing: the commit that adds this section. No document changes: a text of a stated length is read and written as
it was, and a text to the end of its frame was refused at the parse before it.

- **A field of `sce:type="string"` may be `sce:bit-size="tail"`,** within its `sce:max-size`: the rest of the
  bytes its reader is given, a body a parent embeds by `sce:length-from` among them. A text of a number of bits or a
  `vle` is still `validation/attribute-rule-violated` on `sce:bit-size`, whose rule now names both sizes a text may
  have.
- **A decode refuses bytes that are not UTF-8** with the kind a text of a stated length is refused with:
  `CodecError::InvalidUtf8` on Rust, `SCE_FORGE_CODEC_INVALID_UTF8` on C11, judged before the bytes are copied into
  the text's `char` array. The value holds the text as it holds a text of a stated length, and the encode writes
  its UTF-8 and nothing after it.
- **The Rust and the C11 printer print one.** Every other backend refuses a codec that holds one by name
  (`generate/unsupported-feature`, the field named), and so is every document that imports it.

## A Rust scan is handed what its chain admits beside its rule, and a set prints each rule once (ADR 0225, D1 and D3, amendment of 2026-12-17)

Landing: the commit that adds this section. No byte a codec reads or writes changes, and no chain is judged
otherwise; where a chain's rule is printed and what its scan is handed change.

- **`ChainScanTable` holds a rule alone and takes no type parameter.** `ChainScanTable::admitting` is gone. Code that
  wrote `ChainScanTable<&'static ChainAdmit>` writes `ChainScanTable`.
- **`walk_chain_with` takes the admission after the rule:** `&ADMIT`, or `AdmitsEvery` for a chain that states none.
  Regenerated codecs pass it already; code that called the scan with `&SCAN.admitting(&ADMIT)` passes `&SCAN, &ADMIT`.
  The chain's site after it is handed by its place, `&CODEC_FIELD_SITE` (a `&'static ChainSite`), as a table's is.
- **A rule two chains or more of a set state is `CHAIN_SCAN_<digest>` of `super::shared_bodies`,** in place of the
  entry codec's module, whatever codec the chains' entries are of. A set that shares no body may now share a rule and
  so write `shared_bodies.rs`: its consumer declares `mod shared_bodies` beside its codec modules, under no codec's
  feature, as for a shared body (ADR 0225, D6). `generate --with-imports` writes the file; a build that generates one
  document at a time writes `compile_rust_shared_bodies` of the `GeneratedOutput::shared` it collects.
- **The digest in the name of a shared rule moves,** since the admission is no part of it. No code but the generated
  names one.

## A Rust read's admission is its cursor's, and a hook answers only the entries it is shown (ADR 0229, D2, amendment of 2026-12-17)

Landing: the commit that adds this section. No byte a codec reads or writes changes, and no frame is judged
otherwise; where a reader says what it admits, and where it reads what was refused, change.

- **`ChainHook` is `entry` alone.** `ADMITS`, `admission` and `refused` are gone; an impl deletes them.
- **A hook whose `ADMITS` was `false`** is read with from `SceCursor::new(frame).observing()`. Its entries are shown
  as before, and a read with no hook may observe too.
- **`Admitting::new(&ADMISSION_STRICT, hook)` is gone.** The reader writes
  `let mut cursor = SceCursor::new(frame).admitting(&ADMISSION_STRICT);`, reads with `&mut hook` itself, and asks
  `cursor.refused()`, `Option<(ChainSite, RefusedEntry)>`, where it asked `Admitting::refusal`. The answer is that of
  the last frame the cursor read, `None` where it read it whole.
- **A hook that implemented `admission`** names the set it answered on the cursor. One that answered a set per chain
  has no such place: one set judges a read. It writes the one `AdmissionSet` whose rules its sets shared, or reads the
  frames of each set from a cursor of its own.
- **A hook that implemented `refused`** reads `cursor.refused()` after the read that answered
  `CodecError::ChainEntryRefused`. A refusal of the hook's own, `EntryRefused`, is the same verdict and leaves
  `refused()` `None`.
- **`Records` and `SceReader` gain `admitting`, `observing` and `refused`,** as the cursor: a run of records read by
  hand is judged by the set its `Records` names.
- **`TableHook` is `entry` alone,** and a generated `{Codec}Hook` declares `show_table_entry` alone; both are
  generated or the runtime's own. `Admits::admits` and `ChainAdmit::admit` take the reader in place of the hook and
  answer an `EntryAdmitted`; `Admits::noted` is gone.

## A Rust reader's admission set may refuse every entry its chain does not know (ADR 0199, amendment of 2026-12-17)

Landing: the commit that adds this section. No set a document names and no default judges otherwise.

- **`AdmissionSet` gains `pub refuse_unknown: bool`,** `false` in `AdmissionSet::DOCUMENT` and in every generated
  `ADMISSION_<NAME>`. A set written as a literal of every field adds `refuse_unknown: false`; one written
  `..AdmissionSet::DOCUMENT` compiles unchanged.
- **`AdmissionSet::refusing_unknown` is new,** a `const fn`: `static CLOSED: AdmissionSet =
  codec_x::ADMISSION_STRICT.refusing_unknown();`. A reader that refused by hand each entry its chain has no name for
  names it on its cursor, `SceCursor::new(frame).admitting(&CLOSED)`.
- **`Refusal::Unknown` is new:** an entry not marked mandatory that such a set refused. A marked one stays
  `Refusal::UnknownMandatory`. `Refusal` is `#[non_exhaustive]`, so no match breaks.

## A Rust view's kept places are by rank, and the rank of an identity is one number in every build (ADR 0229, D8, amendment of 2026-12-17)

Landing: the commit that adds this section. No byte a codec reads or writes changes, no frame is judged otherwise, and
no field of a generated view is named otherwise. Regenerated codecs need nothing; code that states an admission or a
table by hand does.

- **An admission states every identity in every build.** A `ChainAdmit::new` list that held an element under
  `#[cfg(feature = "x")]` holds it plain, and `.lacking(&[#[cfg(not(feature = "x"))] 0x2])` after `new` names it where
  the build leaves it out. `ChainAdmit::knows` answers `false` for it there, as before, and `ChainAdmit::rank` its place.
- **`ChainAdmit::by_rank` refuses, where its constant is made,** a table of another count than the identities the
  admission states, and one that places an identity it does not state or places one twice. It answered `NO_PLACE`
  for an identity the build did not know, and now answers the place given: it is the table of the kinds a gate asks
  for. The table of the slots of kept entries is `ChainAdmit::kept_by_rank`, which gives such an identity none.
- **`KeptEntry` has no `id`,** and `table::Form::Chain.kept` is `Option<&'static KeptPlaces>`: `kept: &[]` is
  `kept: None`, and `kept: &[KeptEntry { id, at, value_at }]` is `Some(&KeptPlaces { slot_of, places })` with
  `slot_of: &ADMIT.kept_by_rank::<N>(&[(id, 0)])` and `places: &[KeptEntry { at, value_at }]`.
- **No generated view declares a `Noted`.** A tool that bounds an image's stack by the callees of a scan's judge
  names the runtime's in its place: the law's `judge`, `KeepFirst`, `NoteKinds` and the pair of two judges.
- **`NoteKinds::<Asked, N>`, `Asked` a type with `EntryKinds` that says the `N` kinds, and `Judge` for `&mut J` and
  for a pair, are new.** Code with a judge of its own keeps it.

## A compiled Rust machine keeps its delayed sends in slots, and answers `In()` (ADR 0168, amendment of 2026-12-17)

Landing: the commits that add this section. No document changes its meaning and no name a host calls changes: a machine
is started, told events, ticked and asked for its next deadline (`tick`, `tick_in`, `next_ready_at`,
`time_until_next_scheduled_us`) as before. What a Rust machine of the compiled class holds, and which documents are of
it, change.

- **A machine that keeps time holds one instant for each slot** (`sce_rust_runtime::DueSlots<N>`) in place of the
  queue `Engine` keeps its delayed sends in, where the generator proves that no send is armed while it waits.
  `<MACHINE>_DUE_SLOTS` says how many. Its run is `CompiledClock<P, DueSlots<N>>`; code that spelled the run's type
  names it through `<Machine>Machine`, which it was always the alias for.
- **A re-arm says it replaces.** A transition on a timer's own event that arms the timer again keeps the machine on the
  queue unless a `<cancel>` of its id stands before the `<send>` in the same block, since a host may tell the machine
  that event while the timer waits and the document then asks for two. Write
  `<cancel sendid="lease"/><send event="check" id="lease" .../>`. A machine that keeps the queue says in its
  documentation which send keeps it there. A bare-metal document keeps the `sce:scheduler-capacity` it declares: the
  engine's form of it, printed beside the machine, still has a queue to size.
- **A lease that expires strictly after its length is of the class**: `(saturatingSub(lease_ms, ...) + 1) + 'ms'` over
  an input of a declared range is proven a time where the range ends one millisecond below the largest delay. Its sum
  was judged at the whole range of its type before.
- **`In()` keeps no document out** that has no `<parallel>`, no `<history>` and no `<invoke>`: each is printed as what it
  answers. Such a document's `<MACHINE>_FORM` is now `Compiled`, and `<Machine>Machine` the machine printed as its own
  body where it was `Engine<P>`. A host that needs a call only `Engine` has names `Engine<{Machine}Policy>`.
- **The C11 backend** keeps its scheduler, and a document that asks `In()` on its tables, as before.
## A regular expression a run-time value carries is refused by two new codes (ADR 0149, D3)

Landing: the commits that add this section. A value of `regexp[N]`, a regular expression supplied at run time, is a
text of at most N bytes that is an I-Regexp (RFC 9485) whose automaton has at most the build's `regexp_nfa_states`
states; every runtime's reader holds a delivered one to both where it reads it.

- **Two new refusal codes, `invalidRegexp` (22) and `regexpTooLarge` (23).** `sce:std/lift/refusal_code.scxml`
  declares them in its fourth revision. A host that matches the refusal code exhaustively, in Rust (`RefusalCode`),
  C++ (`RefusalCode`), Kotlin, Swift, Go, Python or C, adds their arms; 15, 16, 18, 20 and 21 are no code's. A
  refusal of `regexpTooLarge` names the states its type holds as its bound; one of `invalidRegexp` names none.
- **Rust: `PayloadValue::regexp` is behind the feature `regexp` of `sce-rust-runtime`**, which turns on the
  forge runtime's `regexp` and so asks for Rust 1.87. A consumer that reads no `regexp[N]` names nothing new.
## A Mesh library's generated part is not in a commit (ADR 0097, landing 7)

Landing: the commits that add to this section. It is the move "A Mesh library is taken from a release, or from a
commit with the generator" above told a consumer to prepare for. No type, function or file name changes; a consumer of
a release, or of a release commit, changes nothing.

- **Rust.** `sce-rust-mesh` writes its generated modules in its build script, with `sce-build` (feature `cli`) as a
  build-dependency, so a build that depends on it by path or by git compiles the generator for the host: it needs the
  native build tools `sce-build` needs (libxml2 and a C compiler) and Rust 1.88, which `sce-rust-mesh`,
  `sce-rust-relay`, `sce-rust-trust` and `sce-rust-relay-server` now declare where they declared 1.87. The modules
  keep their paths (`sce_rust_mesh::generated::envelope::Envelope`). A tool that read
  `backends/rust/mesh/src/generated` from a checkout runs `scripts/materialize.sh mesh-rust` first;
  `backends/rust/mesh/generate.sh` is gone.
- **Kotlin.** `backends/kotlin/mesh/src/commonMain/kotlin/generated` is ignored by git, and the module's own build
  writes it before it compiles (the task `materializeSceTrees`), with the `sce-codegen` of the checkout: the build
  compiles it where cargo is on PATH, and fails naming the command that builds it where neither is there. A module
  that holds a release's `generated-provenance.json` compiles the files it came with and asks for no generator.
  `backends/kotlin/mesh/generate.sh` is gone; `scripts/materialize.sh mesh-kotlin` writes the tree by hand.
- **C++.** `sce/src/mesh/generated` is ignored by git, and `sce/CMakeLists.txt` generates the same headers into its
  build tree for `sce_mesh_common`, with the `sce-codegen` a configure of this repository already requires
  (`cmake/SCEFindCodegen.cmake`). A consumer that builds the library with CMake, or links an installed one, changes
  nothing. A build of its own that compiles `sce/src/mesh/*.cpp` from a checkout writes the headers with
  `scripts/materialize.sh mesh-cpp` and adds `sce/src/mesh/generated` to those units' include path: they now include
  `envelope.h` where they included `generated/envelope.h`. `sce/src/mesh/generate_envelope.sh` is gone.
- **Swift.** `backends/swift/mesh/Sources/SceMesh/Generated` and
  `backends/swift/mesh-wss/Tests/SceMeshWssTests/Generated` are ignored by git. In a checkout of a commit, write the
  core's before the package is built: `sce-codegen materialize mesh-swift --into <checkout> --replace`, or
  `scripts/materialize.sh mesh-swift` from the checkout, which builds the generator when it is missing. Write it again
  whenever the pin moves. `backends/swift/mesh/generate.sh` is gone: the manifest
  `tools/codegen/trees/mesh-swift.toml` and that command say what it said.

## The specs crate generates its machines when it is built (ADR 0097, landing 5)

Landing: the commit that adds this section. No type or function of `sce-specs` changes.

- **An application that links `sce-specs`** now builds `sce-build` (feature `cli`) for its host, as a build-dependency
  of the crate, so the machine that builds it has what `sce-build` needs: libxml2 and a C compiler. The `sce-spec`
  command a process runs is built the same way.
- `sce-specs/src/request_life/generated` and `sce-specs/src/import_life/generated` are in no commit, and
  `sce-specs/machines/generate.sh` is gone; `scripts/materialize.sh specs` writes both files to be read.
## A printed Rust codec is written from a consumer's own value where it lies (ADR 0171, amendment of 2026-12-17)

Landing: the commits that add this section; the Rust goldens and generated trees are regenerated after them. The
bytes every encode writes do not change. A consumer regenerates its Rust codecs. It replaces, for every codec the
build prints, what "A Rust codec's encode reads its own forms, and a consumer's type fills the parts" says above; a
codec the build reads by its table stays as that section says, and so do a CBOR and a content-line codec.

A build prints a codec unless it names its hot codecs (`ForgeCompileOptions::inline_decode` as
`InlineDecode::Codecs`): such a build reads the codecs it does not name by their tables where `ColdCodecs` says so.

- **`{Codec}Source` is the trait the writer reads, and any type implements it.** Each accessor returns the field in
  the form the writer takes, not the one the parts hold it in:
  - a byte string is `Bounded<impl ByteRun, MAX, MIN>`: a slice, a `FrameRun` of several, or a run of the consumer's;
  - a list is `BoundedIter<impl ExactSizeIterator<Item = impl {Entry}Source> + Clone, MAX, MIN>`, a walk of the
    consumer's own entries, made by `BoundedIter::new`; no slice of parts is built;
  - an embedded body is `&impl {Body}Source`, in an `Option` where a gate leaves it out;
  - the arm of a variant (`body()`) is `{Codec}VariantForm` over a source of each arm's body;
  - a text is `Bounded<impl TextRun, MAX, MIN>`: a `Text`, or a `FrameTextRun` of the texts it is gathered from,
    which the parts hold;
  - a number and a flag are as before.

  A consumer's `impl {Codec}Source for T` fails with `E0053` (an incompatible type for the trait) at each accessor
  whose type moved.

  ```rust
  impl CodecRepeatBasicSource for Fragments {
      fn frags(&self) -> BoundedIter<impl ExactSizeIterator<Item = impl CodecRepeatElemSource> + Clone, 32> {
          BoundedIter::new(self.0.iter()).expect("the sender holds at most 32")
      }
  }
  ```

- **`{Codec}Parts::of` and `{Codec}EnvelopeParts::of` are gone.** Hand the value itself to the writer:
  `{Codec}Parts::of(&src).encode(&mut sink)` is `{Codec}Wire::encode_form(&src, &mut sink)`. `{Codec}Wire::size_of`,
  `measure`, `write_window`, `tag_of` and `input_{i}` take the value too, where they took its parts. The parts stay
  and implement the source, so a sender that fills them, and `{Codec}Parts::encode`, change nothing.
- **An arm's entry takes a source of the envelope and a source of the body**: `encode_{arm}(&record, &body, w)` and
  `count_{arm}(&record, &body)`, where `record` implements `{Codec}EnvelopeSource` and `body` the arm's
  `{Body}Source`. The envelope's parts and the body's parts are accepted as before.
- **A chain placed by identity is `{Codec}{Chain}Source`**: an accessor for each identity the chain knows, which
  returns the entry or none, `forwarded`, the entries sent on unread, and `entries`, provided, the walk of both. A
  record that holds its entries by their identity implements it and presents the chain by `self.{chain}.entries()`;
  an entry it does not hold is no slot and writes no byte. `{Codec}{Chain}Placed` implements it, so a sender that
  fills one and puts it in the parts changes nothing; code that calls the placed value's `entries()` itself brings
  the trait into scope, since the method is the trait's now.
- **A source that relays what it read lends a crossed arm on**: `{Codec}VariantForm` has `Crossed` in every build
  where an arm of the codec is crossed (ADR 0072, amendment of 2026-12-15), so `body()` answers
  `{Codec}VariantForm::Crossed(arm.lend())` of the arm a decode or a batch handed it. The writer writes its bytes as
  they were read, and a count is as many.
- **A count is the source's**: `size_of` and `count_{arm}` answer the number of bytes the writer writes for the same
  value, and a counting sink (`CountSink`, or one of the consumer's) handed to `encode_form` runs the writer itself.
- **The writer is one function for each type of source**, out of line where its set writes it more than once. A
  program that writes one codec both from its parts and from a type of its own holds two copies of it; it holds one
  where every send goes through one of the two.
- **No chain keeps an identity in a field named `entries`**, since the source's walk has that name: the generator
  refuses such a codec where it prints it, as it did under `sce:source="in-place"`. Rename the `keep`.
- **A build that names hot codecs decides the trait codec by codec.** The structs, enums and fields are the same
  whichever codecs it names; the accessors of `{Codec}Source` are a printed codec's or a table's. A consumer that
  implements a codec's source and wants one implementation for every build states `sce:source="in-place"` on the
  codec and on each codec it holds: no build reads such a codec by its table. The statement asks for nothing else.

## The Rust TLS runs on `aws-lc-rs` and offers a post-quantum key exchange (ADR 0079, amendment of 2026-12-18)

Landing: the commit that adds this section. It is for a consumer that builds `sce-rust-mesh` with `wss`, `https` or
`tls`, `sce-rust-relay` with `wss` or `serve`, `sce-rust-relay-server`, `sce-rust-peer-capi` or
`sce-rust-host-http`. No function or type a host calls changes: `sce_rust_mesh::tls::provider` is still where the
cryptography is named, and is now the re-export of `sce_rust_tls::provider`, a new crate.

- **What the build needs.** The C library behind `aws-lc-rs` (AWS-LC) is compiled where `ring`'s C and assembly was:
  by a C compiler for the target, found as before (`CC_<target>`, the NDK's clang, Xcode's), with no CMake, bindgen or
  Go. Three targets differ. For `x86_64-unknown-linux-musl` the compiler must read musl's headers (`musl-gcc`); the
  host's own `gcc`, which served `ring`, does not. For Windows on aarch64 it is `clang-cl`. For Windows i686, NASM is on
  PATH; for x86_64 NASM is used where it is there and is not needed.
- **An application that uses rustls itself** and left its provider to be inferred, with `ring` as the only one compiled
  in, now has two in its build: `ClientConfig::builder()` and `ServerConfig::builder()` then panic, naming
  `CryptoProvider::install_default`. Turn off `ring` in the application's own rustls feature list, install a default
  when the program starts (`CryptoProvider::clone(&sce_rust_mesh::tls::provider()).install_default()`), or pass a
  provider to `builder_with_provider`. An application that named `rustls::crypto::ring` and had the module only because
  these crates turned it on asks for rustls's feature `ring` itself.
- **rustls is 0.23.44 or later**, with `aws-lc-rs` 1.18 or later, whose C library holds nothing under the OpenSSL
  licence. A lock that holds an older rustls moves with `cargo update -p rustls`.
- **On the wire** a client offers X25519MLKEM768 first and X25519, P-256 and P-384 after it, so an end that does not know
  the hybrid is reached as before. The `ClientHello` is about 1.2 kB longer, past one TCP segment: a middlebox that
  takes it in one segment only is what to look at if a handshake stops where it did not.

## The TLS provider is the application's, and SCE gives the default (ADR 0079, amendment of 2026-12-18)

Landing: the commit that adds this section. It is for a consumer that builds `sce-rust-mesh` with `tls`, `wss` or
`https`, `sce-rust-relay` with `wss` or `serve`, or `sce-rust-host-http`. Every constructor of a TLS configuration
takes the `CryptoProvider` it runs on from its caller; none installs a process default or reads one.

- **`tls::provider` is gone.** The default is `sce_rust_tls::default_provider()`, re-exported as
  `sce_rust_mesh::tls::default_provider`, `sce_rust_relay::tls::default_provider` and
  `sce_rust_host_http::default_provider`. It is one value for the process (`Arc`), rustls on `aws-lc-rs` offering
  X25519MLKEM768 first, as before. The type is re-exported as `tls::CryptoProvider` and
  `sce_rust_host_http::CryptoProvider`.
- **Each constructor takes the provider as its last argument**:

  | Was | Is |
  |---|---|
  | `tls::client_config(&roots)` | `tls::client_config(&roots, provider)` |
  | `tls::server_config(chain, key)` | `tls::server_config(chain, key, provider)` |
  | `https::server::server_tls(chain, key, client_authorities)` | `server_tls(chain, key, client_authorities, provider)` |
  | `HyperTransport::new(settings)` | `HyperTransport::new(settings, provider)` |
  | `NetworkTransport::new(policy, settings)` | `NetworkTransport::new(policy, settings, provider)` |
  | `WssLink::new(base, token)` | `WssLink::new(base, token, provider)` |
  | `WssLink::believing(base, token, &roots)` | `WssLink::believing(base, token, &roots, provider)` |

  A host with no reason to choose passes `default_provider()`.
- **`sce_rust_mesh::wss::connect` and `connect_authenticated` take the client's configuration**, made once with
  `tls::client_config(&tls::Roots::Public, provider)`, after `server` (after `token` for the second), where they
  made one on each dial. Keep it and pass a clone to every dial, so a dial again resumes the session of the last. A
  `ws://` dial passes it unused. A host may now believe a private authority here too (`Roots::Only`).
- **The public authorities are read once and shared**; a `Roots::Public` configuration is no longer one shared
  value, so two calls of `client_config` answer two configurations.
- **To bring another provider** (`ring`, a FIPS build of AWS-LC, a provider of the platform), take the crates with
  `default-features = false` and pass yours to each constructor. `sce-rust-mesh`, `sce-rust-relay`,
  `sce-rust-host-http` and `sce-rust-tls` each have the feature `default-provider`, on by default; with it off no
  crate of SCE compiles AWS-LC or `ring` into them, and `default_provider` is not there. `sce-rust-trust`,
  `sce-rust-peer` and `sce-rust-mls` take the Mesh and the relay without it. The Mesh's `https-conformance` kit
  turns it on, for its own servers and proxies. Turn the default off in every SCE crate the build names: one that
  keeps it compiles AWS-LC in again. `sce-rust-peer-capi` and `sce-rust-relay-server`, which are programs and the
  library of the C ABI, run on the default.
- **Which targets are built.** Every gate on a build machine builds these crates for x86_64 Linux with glibc, the
  one target a build has verified. `.github/workflows/tls-targets.yml` builds them for aarch64 Android, aarch64 iOS,
  aarch64 macOS, x86_64 Windows with MSVC and x86_64 Linux with musl; until its run for a target is green, what the
  section before this one says that target needs is a reading of the crates' documentation.
- **The HTTPS binding's secrets and incarnations** (`draw_install_secret`, `draw_epoch`, `Freshness::draw`) are drawn
  from the operating system's random source (`getrandom`), whatever provider the TLS runs on; they read the
  provider's `secure_random` before. Their signatures are unchanged.
## A Rust chain may write the identities it keeps from fields of their own: `tail` (ADR 0180, amendment of 2026-12-18)

Landing: the commit that adds this section. No byte any codec writes or reads changes, and a codec whose document does
not state `tail` generates as it did. SR30.

- **A chain that states its admission may state `tail="list"` or `tail="none"`** on its `<sce:tlv-chain>`, beside a
  `<sce:known keep>`, never beside `place`; the chain is ended by an entry flag and gated by `sce:present-if`. Each
  identity it keeps in every build, other than one an `<sce:entry-flag-bind>` waits for, is then a member of the
  codec's parts named by its `keep`, a `Maybe` of the parts of its body's codec (the `body` codec, or the codec of
  the arm of the entry codec's variant its bits select: the unit arm's empty parts, the integer arm's `value: u64`,
  the byte string arm's run), and an accessor of `{Codec}Source` that returns `Option<&impl {Body}Source>`. The
  chain's own member holds the entries written after them, within `max-depth` less the kept fields, under
  `tail="list"`, and is gone under `tail="none"`.
- **A sender fills the fields** where it staged each entry in a slot of its own and copied the slots into a list:
  `value: Maybe::some(..)` for the entry, `Maybe::none()` for none. The encode writes each present field in the order
  the document states the identities, then the list, sets the flag that another entry follows on each but the last
  and the gate flag of the chain where any entry is; `size_of` counts the same bytes.
- **A body that says an input the chain hands after a marker is held clear.** A field's entry follows no entry a bind
  waits for, so the value of a query (`0x43`, a ZBuf that says `after_shm` by its arm) is written in its inline arm
  and the encode refuses a value that says it follows the marker, `CodecError::PresentIfMismatch`, before a byte is
  written: the codec states `sce:encode-may-fail="true"`. Such a sender builds no list and no `Lawful` of one.
- **A consumer's own `impl {Codec}Source`** adds one accessor for each kept field, returning `None` where it holds
  every entry in its list: the codec's owned value and its view do so, and their `{chain}()` presents every entry.
- **`BoundedIter::widened` and `Lawful::widened`** are new in the runtime: the same walk under a bound no smaller,
  checked where the program is built.
- **Every other backend refuses such a chain by its tail** (`generate/unsupported-feature`). No table writes it, so
  every build reads and writes such a codec by its printed body.

## A Rust read walks each chain through its hook, handed the rule of its site and a keep (ADR 0225, D7, amendment of 2026-12-18)

Landing: the commit that adds this section. No byte a codec reads or writes changes, and no entry is judged, shown,
kept or noted otherwise; what a chain's read hands its walk changes.

- **A codec prints `<CODEC>_<FIELD>_SITE_RULE`**, a `static ChainSiteRule<A>` beside each chain's scan table: the
  chain's site, its scan table, what it admits (`&'static ChainAdmit`, or `AdmitsEvery`) and the slot and kind of
  each rank its view keeps and notes. Its read calls `ChainHook::walk::<W, _, K>(hook, reader, &RULE, &mut keep)`
  and takes the count it answers, a `u32`.
- **`walk_chain_with` takes the reader, the hook, the rule and the keep**, in that order, and answers a `u32`.
  Code that called it with eight arguments builds a `ChainSiteRule::new(&SITE, &SCAN, admit, slot_of, kind_of)`
  and a keep. `walk_chain` takes the reader, the hook and the keep.
- **`ChainScan`, `ChainScanned`, `KeepFirst` and `Kept::nothing` are gone.** The keep is
  `Kept::new(args)`, the inputs the first entry is read with, made with `.keeping(&mut slots)`,
  `.noting(&mut first_of_kind)`, `.heading(&mut first)` and `.judging(&mut judge)` as the site needs; where the
  first entry ended is `keep.first_end()`. The tables of a slot and a kind by rank are the rule's.
- **A hook may name a walker of its own** by overriding `ChainHook::walk`; one that does answers what the runtime's
  walker answers. `ChainSiteRule::site` tells its chains apart. `ChainAdmit::rank_of`, `ChainAdmit::judge`
  (whether an entry is shown, or the `RefusedEntry` it is) and `ChainAdmit::admits` (the same, recorded in the
  reader) are the admission's steps, public for such a walker.
- **A chain that carries a value from one entry to the next is scanned by its table** whether it states its admission
  or not: its codec prints a scan table and a site rule in place of the `ChainScanRule` impl of its typed rule. A
  chain whose end flag is of no carrier its entry answers keeps its typed rule and `walk_chain`.
- **The one body of the views a set reads alike takes `_rule_<field>`**, the rule of each chain's site, in place of
  `_site_<field>`.

## A Rust walker asks a chain's admission once for each entry: `Admits::admit` (ADR 0225, D7, amendment of 2026-12-20)

Landing: the commit that adds this section. No byte a codec reads or writes changes, no entry is judged, shown, kept
or noted otherwise, and no generated code changes.

- **`Admits::rank` and `Admits::admits` are one method, `Admits::admit`,** which answers an `EntryAdmitted`: whether
  the entry is shown, and the rank of its identity, `None` where it is refused. `Admits` is sealed and its methods
  are the runtime walker's, so only code that called them on an admission of its own changes: it calls
  `admit.admit(reader, site, carrier, bytes, &mut seen)` in place of `rank` and then `admits`.
- **`ChainAdmit::admit` is public,** the one call the runtime's walkers make for each entry. A hook's own walker may
  call it in place of `ChainAdmit::rank_of` and `ChainAdmit::admits`, which stay, as `ChainAdmit::judge` does.
- **The `seen` a judgement notes holds only the identities whose repeat the chain refuses.** A walker of its own
  that read its bits finds none set for an identity whose document keeps the last of its repeats.
## A Python codec field named `dispatch` is refused (ADR 0202)
## A Python codec field named `dispatch` or `staticmethod` is refused (ADR 0202)

Landing: the commit that adds this section. No byte any codec writes or reads changes.

- **A codec field, flag, or a CBOR or content-line entry named `dispatch` is refused on Python**, with
  `validation/reserved-code-identifier` and the reason that it is a method a generated Python codec class defines.
  A codec whose variant is read by its peek defines `dispatch` as a static method of its class, and a field of
  that name replaced it, or was replaced by it. The name is refused on every Python codec, as `_decode_at` is,
  whether or not the codec defines the method. A consumer renames the field.
- **A codec field, flag, or a CBOR or content-line entry named `staticmethod` is refused on Python** as well, with
  the reason that the generated class body evaluates it: the `@staticmethod` on `dispatch` comes after the
  fields, and a field of that name with a default would be called in its place. Before, the name was accepted.

## A Rust chain reads a known body once and hands its view to the hook: `BodyHook` (ADR 0225, D7, second amendment of 2026-12-20)

Landing: the commit that adds this section. No byte a codec reads or writes changes, and no verdict does: each entry
is judged, its body read, shown, kept and noted as it was, and an observer reads every frame whole. What reads a
known body, and what a hook is shown of it, change.

- **A hook is shown each known body as the view its codec read, before the entry: `BodyHook<'f, V>`.** Its one
  method, `body(&mut self, site, id, body: &V, bytes: &'f [u8])`, does nothing unless the hook says otherwise, and an
  `Err` it answers refuses the frame as one `ChainHook::entry` answers does. A codec's hook trait asks for the
  `BodyHook` of each view a body of its chains is read as, so a consumer's hook of a codec whose chain reads a body
  by a codec adds `impl<'f> BodyHook<'f, CodecXView> for MyHook {}` for each such view (`CodecXView<'f>` where the
  view borrows the frame), and moves into `body` what its `entry` read again of the body. `()` is every
  `BodyHook`.
- **The read of a body is the generated codec's: `{Codec}{Field}Bodies`**, a type that implements `ChainBodies` and
  reads each identity's body by the codec the reader's set names for it, else the document's, through the runtime's
  `read_known_body::<W, H>`. The rule of such a chain's site admits by `AdmitsReading<{Codec}{Field}Bodies>`
  (`AdmitsReading::new(&ADMIT)`) in place of `&'static ChainAdmit`; `Admits` names the bodies it reads
  (`Admits::Bodies`, `()` but for `AdmitsReading`). A hook's own walker (`ChainHook::walk`) adds the bound
  `A::Bodies: ChainBodies<'f, Self>` and calls `walk_chain_with::<W, Self, A, K>` as it did, or calls
  `rule.read_body(reader, hook, carrier, rank, bytes)` after `admit` where it walks by hand.
- **`ChainRules` is the reserved value alone.** `ChainRules::reading`, `KnownBody`, `BodyRead` and `read_body` are
  gone, and so is `AdmissionSet::body_of`: `SetBody` is `{ site, id, codec }`, and `AdmissionSet::body_codec(site,
  id)` answers the name of the codec a set reads an identity's body by. A `SetBody` written by hand drops its
  `read`.
- **`Admits::admit` and `ChainAdmit::admit` take no entry bytes, nor do `ChainAdmit::admits` and
  `ChainAdmit::judge`**, which take no site either: the judgement reads no body. `ChainAdmit::admit(reader, site,
  carrier, &mut seen)` answers the same `EntryAdmitted`.
- **A table's hook reads the bodies of the chains a table admits: `TableHook::read_body`**, whose default reads none.
  Each generated hook trait answers it by `read_table_body`, hidden, and `{Codec}TableHook` calls it; a
  `ChainHookOf` reads by the bodies `.reading::<B>()` names.
- **An admission shared by a set's chains is printed in its entry codec's module whatever bodies they read.** The
  `super::shared_bodies::CHAIN_ADMIT_<digest>` of a chain that read a body is now `super::<entry>::CHAIN_ADMIT_<digest>`
  under another digest; an admission that read none keeps its name. A view whose chains read a body is read by its
  own body, not by one its set shares.

## A Rust chain reads its bodies by the bodies of its entry codec, one walk for all (ADR 0225, D7, third amendment of 2026-12-20)

Landing: the commit that adds this section. No byte a codec reads or writes changes, and no verdict does. The
walker of the chains of a set over one entry codec that read a body is one instance again, where the second
amendment made one for each such chain.

- **The bodies are the entry codec's: `{Entry}Bodies`, in the entry codec's module,** for every chain of the set
  over it that reads a body, in place of each chain's `{Codec}{Field}Bodies`. A chain's site rule admits by
  `AdmitsReading<super::{entry}::{Entry}Bodies>`, and the number of the codec each rank's body is read by is a
  constant of the chain's module, `{CODEC}_{FIELD}_BODIES`. A document generated alone keeps a type of each
  chain's own, `{Codec}{Field}Bodies`, numbered alike.
- **A codec's hook trait asks for `{Entry}BodiesHook<'f>`,** the `BodyHook` of each view any chain of the set over
  the same entry reads a body as, not only the views its own chains read. A hook that answered its own codec's views
  alone adds `impl<'f> BodyHook<'f, CodecXView> for MyHook {}` for each other view (`CodecXView<'f>` where the view
  borrows the frame); a hook that implements `BodyHook` for every view, `()` among them, changes nothing. The hook
  trait of a codec none of whose chains reads a body asks for nothing new.
- **The entry codec's module names the walk of each codec a body over it is read by.** A consumer that compiles
  the entry codec's module compiles those codecs' modules too; an arm read only for identities known under a
  feature is under that feature's `cfg`.
- **`ChainBodies` reads by a codec's number:** `read(reader, hook, set, (site, id), body, entry)`, with
  `numbered(name)`, the number of the codec a set names, and the provided `read_ranked`, which reads a rank by the
  set's codec for the identity, else the chain's number. A `ChainBodies` written by hand moves to the number.
- **`AdmitsReading::new(&ADMIT, NUMBERS)`** takes the chain's numbers, `NO_PLACE` for a rank no codec reads.
- **`TableHook::read_body` takes the identity beside the site, `(site, id)`,** and so does a generated hook
  trait's `read_table_body`; `ChainHookOf::reading::<B>(numbers)` takes the chain's numbers.

## A Rust chain over an entry admits by one type, its numbers in its bodies' table (ADR 0225, D7, fourth amendment of 2026-12-20)

Landing: the commit that adds this section. No byte a codec reads or writes changes, and no verdict does. The walker
is one instance for each entry codec and hook again: the chains over an entry that read no body walk by the instance
the chains that read one do.

- **Every chain that states an admission admits by `AdmitsReading<B>`.** `&'static ChainAdmit` no longer
  implements `Admits`. `B` is `super::{entry}::{Entry}Bodies` where the set reads a body of any chain over the
  entry, those that read none among them, and `()` where it reads none. A hand-written rule moves from
  `ChainSiteRule::new(&SITE, &SCAN, &ADMIT, ..)` to `ChainSiteRule::new(&SITE, &SCAN, AdmitsReading::new(&ADMIT), ..)`.
- **The numbers are a table of the bodies type, and the admission holds where its own start:** the type that reads
  the bodies implements `ChainBodyNumbers`, whose `NUMBERS` holds one number by rank, `NO_PLACE` for a rank no
  codec reads, the run of each admission over the entry once, end to end; `ChainAdmit::new(..).reading(at)` gives an
  admission the place its run starts (a `u16`, `NO_BODIES` where it reads none), so the admission holds no pointer
  and keeps its size. `AdmitsReading::new(&ADMIT)` takes the admission alone, and a `static` rule whose admission
  runs past its bodies' table does not compile. `{CODEC}_{FIELD}_BODIES` is gone. Chains that read their bodies by
  the same codecs share one admission in the entry codec's module; a chain that reads by others prints its own. A
  hand-written bodies type adds `impl ChainBodyNumbers` beside its `impl ChainBodies`, which now requires it.
- **A codec's hook trait asks for `{Entry}BodiesHook<'f>` wherever a chain of it states an admission over an entry
  whose set reads a body,** though none of its own chains reads one. A hook written for one codec adds an empty
  `BodyHook` `impl` for each other view, as the third amendment says.
- **`ChainBodies::read` takes the number of the codec, `body: u8`, and `read_chosen` the place of the rank's number
  in the table, `place: usize`;** `read_ranked` is gone, and the walker reads the number of an entry's rank off the
  table at the admission's place plus the rank. `TableHook::read_body` and a generated hook trait's
  `read_table_body` take that place, `place: usize`, in place of the rank, and `ChainHookOf::reading::<B>()` takes
  nothing.
  `ChainBodies::READS` says whether a bodies type reads any body (`()` reads none).
- **The read of a body is `read_entry_body`, out of line:** the walker calls it only for an entry whose admission
  holds a place, so an entry of a chain that reads no body takes one test and no call. `ChainAdmit::admit` stays out
  of line and generic over nothing.
- **An arm of `{Entry}Bodies` is compiled only where its codec is read.** Each arm, and the trait that asks a hook
  for its view, is under the `cfg` of the features its identities are known under, and of the builds the set's
  documents compile the codec's module in (an import a document names only in arms or for identities under features
  is compiled in a build with one of them). The documents cannot see a consumer that gates a codec's module under a
  feature no document states: the entry codec's module then names it in a build that leaves it out, and the build
  fails to resolve the path. Such a consumer gates the entry codec's module under the same feature, or states the
  feature in the documents (`feature=` on the arm or the `<sce:known>` the codec is read for).

## A Rust chain judges a body no hook looks at without the hook: `BodyHook::SHOWS` (ADR 0225, D7, fifth amendment of 2026-12-20)

Landing: the commit that adds this section. No byte a codec reads or writes changes, and no verdict does: a body its
codec refuses, or that leaves bytes unread where the chain refuses that, still refuses its entry. What is generic over
the hook changes: a hook none of whose `BodyHook` impls looks at a body instantiates no read of a body of its own.

- **`BodyHook` states whether the hook looks at the view: `const SHOWS: bool`, required.** Every `impl BodyHook`
  adds it: `const SHOWS: bool = true;` where `body` does something, `false` where the impl is empty. A hook whose
  `SHOWS` is `false` has each body judged by its codec alone and is never called; `()` says `false`.
- **The bodies are the set's: `super::shared_bodies::SetBodies`,** one type in the set's module of shared bodies,
  numbered once for the set, in place of each entry codec's `{Entry}Bodies`. Every chain over an entry one of whose
  chains reads a body admits by `AdmitsReading<super::shared_bodies::SetChains, super::shared_bodies::SetBodies>`,
  `()` in place of the bodies elsewhere. A document
  generated alone prints one type of its own, `{Codec}Bodies`, in place of `{Codec}{Field}Bodies`.
- **A codec's hook trait asks for `SetBodiesHook<'f>`,** the `BodyHook` of each view any chain of the set reads a
  body as, not only those over its own entry codec. A hook that answered the views of one entry adds an `impl`
  for each other view, `const SHOWS: bool = false;` and nothing else where it does not look at it.
- **`ChainBodies` is generic over no hook,** and `ChainBodyNumbers` is gone into it: `READS`, `CODECS` (the name
  of each codec's document by its number, which replaces `numbered`), `NUMBERS` and `judge(number, body,
  refuse_unread)`. What a hook is shown is `ChainBodiesShown<'f, H>`: `SHOWN` and `read(reader, hook, entry_of,
  number, body, refuse_unread)`. The bound a hand-written walker states, `A::Bodies: ChainBodies<'f, Self>`, is
  `A::Bodies: ChainBodiesShown<'f, Self>`.
- **A body is read by `read_known_body::<W>(body, refuse_unread)`,** generic over the walk alone, which answers the
  view; `judge_known_body::<W>` drops it, and `show_body(reader, hook, entry_of, &view, body)` shows it to a hook
  whose `SHOWS` holds. The walker's one step is `body_step::<B, H>`, which calls `judge_entry_body::<B>` or
  `read_entry_body::<B, H>` by `B::SHOWN`; `ChainAdmit::known_body` answers the body of an entry, its number and
  identity, or nothing.
- **An admission holds where an entry's body starts: `ChainAdmit::new(..).reading(at, body_at)`,** `body_at` a
  `u8` beside the place of its numbers; the admission keeps its size.
- **`TableHook::read_body(reader, admit, (site, id), rank, entry)` answers nothing** and records a refusal on the
  reader; a generated hook trait's `read_table_body` takes the same and answers whether its codec read the body.
- **The rule of a chain's site is a constant of places, not a `static`:**
  `ChainSiteRule::new(&SITE, T::SCAN_.., admit)`, `admit` an `AdmitsEvery::<T>::new()` or `AdmitsReading::<T, B>::new(T::ADMIT_..).placing(slots, kinds)`, each a
  `u16` place. `T: ChainTables` holds `SCANS`, `ADMITS` and `PLACES`, each value once, named `SCAN_`, `ADMIT_`
  or `PLACES_` and the digest of its expression: the set's `super::shared_bodies::SetChains`, or `{Codec}Chains`
  in the module of a codec generated alone. The statics `{CODEC}_{FIELD}_SCAN`, `_ADMIT` and `_RULES`, and the
  shared `CHAIN_SCAN_*` and `CHAIN_ADMIT_*`, are gone; what a chain reserves is made in its admission's entry. A
  place no run has is `NO_PLACES`; a type of tables written by hand makes its places with `places_of::<N>(runs)`.
- **`ChainHook::walk` and `walk_chain_with` take the rule by value: `rule: ChainSiteRule<A>`.** A hand-written
  walk drops the `&`; the rule is the site's pointer and its places, 16 bytes on x86_64 and 12 on thumbv7em.
- **A table's row names both by place:** `Form::Chain { scan: &<T as ChainTables>::SCANS[T::SCAN_.. as usize],
  admit: Some(&<T as ChainTables>::ADMITS[T::ADMIT_.. as usize]), .. }`, and a view's kept places are made by that
  admission, `<T as ChainTables>::ADMITS[..].kept_by_rank::<N>(..)`.
- **A rule answers the places of one rank: `ChainSiteRule::placed(rank)`,** the slot and the kind as `usize`,
  `usize::MAX` where it places none, and `places_by_rank()`, whether it places any, in place of `places()`, which
  answered the two runs as slices. `Admits` answers the same two (ADR 0225, D7, sixth amendment).
- **`Admits::admit` and `Admits::Seen` are gone.** A hand-written walk reads `rule.admission()` once and calls
  `ChainAdmit::admit(reader, site, carrier, &mut seen)`, `seen` a `u64`, for each entry where it is `Some`; where it
  is `None` every entry is shown with no rank. `rule.read_body(..)` is as it was.
- **A set's body names its codec by number: `SetBody { site, id, number }`,** `number` the place of the codec's
  document among the codecs of the chain's bodies. A `SetBody` written by hand replaces `codec: "<document>"` with
  `number: codec_number(<B as ChainBodies>::CODECS, "<document>")`, `B` the bodies the chain admits by;
  `codec_number` answers `NO_PLACE` for a name `B` reads by no codec, and such a body reads as a set that names
  none. `AdmissionSet::body_codec(site, id)` is `AdmissionSet::body_number(&site, id)`, which answers the number,
  and `ChainAdmit::known_body` takes `B::NUMBERS` in place of `(B::CODECS, B::NUMBERS)`.
- **A keep's judge and first entry are its types (ADR 0225, D7, seventh amendment):**
  `Kept<'n, E, K, J = (), F = NoFirst>`. `.judging(judge)` and `.heading(&mut first)` change the type, so a
  binding of a keep that calls them states `Kept<'_, E, K, _, _>`. `walk_chain`, `walk_chain_with` and an
  override of `ChainHook::walk` take `keep: &mut Kept<'_, E, K, impl Judge<E>, impl HoldsFirst<E>>`. A judge
  written by hand keeps `Judge::judges` at its default, `true`. `keep_judged` is gone.
- **`ChainBodies::judge(number, reader: &mut SceReader<'_>) -> bool`** reads the body `reader` holds by the codec
  of `number` and answers whether a codec has it. A hand-written impl's arms are `judge_known_body::<W>(reader)`
  and `_ => false`. `ChainBodies::CHOSEN_BY_SETS` (default `true`) is `false` where no admission set names a
  body's codec, and then the read asks no set. `ChainAdmit::known_body::<B>(reader, entry_of, rank, entry)` reads
  `B::NUMBERS` itself.
- **A rank is a witness: `ChainSiteRule::placed(rank: Option<Rank<T>>)`,** and `Admits::placed` the same, `T` the
  set's tables. A hand-written walk admits each entry by `rule.admit(reader, carrier, &mut seen)`, which answers
  `SiteAdmitted { shown, rank }`, and keeps it by `rule.placed(admitted.rank)`; `Rank::get` is the number, which
  `body_step` takes. Only the runtime makes a `Rank`, so the places are read with no test of their table's bound
  and no `unsafe` in the walk; a rank another admission made places the entry nowhere.

## A C11 codec holds a group of two lists of one count, or of a chain's memberships, by its arms (ADR 0065 §6 R4, R5, R6a)

Landing: the commit that adds this section. No byte a codec reads or writes changes, and no verdict does, except
that a value whose two lists of one count differ in count is now refused by its check (`INCONSISTENT_SOURCE`), as
the Rust and C++ codecs refuse it. What changes is the C11 type of a codec with such a group, which the C11
printer now prints from the codec's plan instead of leaving to the template encode.

- **A group is a kind and its arms.** Where a group of a codec `{codec}` is chosen by a condition, its member of the
  codec's struct is `{group}` of `{codec}_{group}_t`: a `kind` of `{codec}_{group}_kind_t` (one enumerator per
  arm, as `{CODEC}_{GROUP}_{ARM}`) and `arm`, a union of each arm's struct `{codec}_{group}_{arm}_t`, which holds
  only the members present in that arm (`v.extensions_has_0x12.arm.has0x12.slices`). The flat members that each held `present` and `value` are gone. Read a member through the arm its
  kind names; set the kind and that arm's members to write one.
- **Two lists of one count are one pair.** An arm that holds both holds `{codec}_{group}_{first}_{second}_t` with
  `first` and `second`; the count the frame writes once is their common `len`, and no count member is held.
- **A group of a chain's memberships holds the chain as the arm says.** Where the arm says a bare entry of a kind is
  present, it holds `{codec}_{group}_{chain}_placed_t`: `rest` (the other entries) and `place` (where the bare
  entry stands among them). Where the arm says the chain may be absent, it holds an optional of the chain's list.
  Elsewhere it holds the chain as it is, and the check refuses a chain whose kinds disagree with the arm
  (`PRESENT_IF_MISMATCH`).
- **A CBOR entry may be a record or a union,** which C11 refused before: a record is a struct of its fields and a
  union a kind and its cases, written as the Rust codec writes them.

## A Rust walk of a byte run is handed a callback of two words: `OnBytes` (ADR 0204, amendment of 2026-12-22)

Landing: the commit that adds this section. No byte a codec reads or writes changes, no golden moves and nothing is
regenerated: no generated code implements or calls a walk. What changes is the type a walk is handed its callback as,
so every `RunWalk` a consumer implements, and every call of `each` it makes, is written again.

- **`RunWalk::each` takes `OnBytes<'_>` by value** where it took `&mut dyn FnMut(&[u8])`, and so does
  `FrameRun::each`. Import `sce_forge_runtime::codec::OnBytes` beside `RunWalk`, take the callback as `mut f`, and
  hand each slice by `f.call(slice)` where the walk wrote `f(slice)`:

  ```rust
  use sce_forge_runtime::codec::{OnBytes, RunWalk};

  // Was: fn each(&self, f: &mut dyn FnMut(&[u8])) { ... f(self.chunks.bytes(id)); ... }
  impl RunWalk for Chained<'_> {
      fn len(&self) -> usize {
          self.len
      }

      fn each(&self, mut f: OnBytes<'_>) {
          let mut at = Some(self.first);
          while let Some(id) = at {
              f.call(self.chunks.bytes(id));
              at = self.chunks.next(id);
          }
      }
  }
  ```

  A walk made of other walks hands each of them `f.reborrow()` and may call `f` again after; a walk that hands its
  callback on whole, as its last act, passes `f` itself.
- **A call of `each` lends its closure through `OnBytes::new`:** `run.each(OnBytes::new(&mut |slice: &[u8]| ...))`
  where it wrote `run.each(&mut |slice| ...)`. The closure is borrowed for the call and its captures are the caller's
  again after it, as before.
- **`OnBytes` is neither `Send` nor `Sync`.** A walk that handed its `&mut dyn FnMut` to another thread did not
  compile before either (it is not `Send`); one that does so now has the same answer.
- **An image's stack reading names a new function.** A consumer that reads the worst-case stack of its images
  statically and stated `<W as sce_forge_runtime::table::layout::RunWalk>::each` reaching
  `sce_forge_runtime::bounded::write_walked::{closure#0}` states instead that each `each` reaches
  `sce_forge_runtime::table::layout::hand::<sce_forge_runtime::bounded::write_walked::{closure#0}>`, the one function
  the callback calls for that closure, and that this function, or the closure where it is not inlined into it, reaches
  the sink's presentation (`<ErasedSink<K> as ByteSink>::put_bytes`). `scripts/codec_frame_probe.sh` states the
  pairs for `tools/mcu_stack/worst_case_stack.py` (`--dyn`).
- **What an image holds of a walk's callback:** one function for each closure type lent to a walk, and no table, shim
  or relocation of one, where a `&mut dyn FnMut` put all three in for each closure type.
## A read to the end of the frame is the last read of its codec (ADR 0102, amendment of 2026-12-22)

Landing: the commit that adds this section. No byte a codec reads or writes changes. What changes is which documents
are accepted: a list read until the frame ends (`<sce:repeat until-eof="true">`) is held where a `tail` already
was, as the last read of its codec.

- **No field after a list read to the end.** A field declared after such a list is never read, since the list's
  read takes every byte left, so the document is refused at the list's `count` (`validation/attribute-rule-violated`,
  naming the field after it), where its `until-eof` is written. Give the list a count the codec reads
  (`count="<field>"`) or declare the list last.
- **No variant after a read to the end.** A codec whose variant's arm would be read after a list read to the end or a
  `tail` is refused at that element the same way, the arm being what is read after it.
- **A list read to the end may hold an element that reads to the end only as its last**, which the encode of a
  value holds. A value that places one elsewhere writes octets that decode to another value; the codec's encode is to
  refuse it, a refusal ADR 0102's amendment of 2026-12-22 names as owed. Every decoded frame holds the rule already.

## The Rust runtime's records are numbers a sink is handed, and their text is a catalog (ADR 0244)

Landing: the commit that adds this section. No byte a codec or a machine reads or writes changes, and a `log`
logger receives the records it received, at the same level, under the target `sce`, in the same text.

- **`helpers::entry_exit` takes the state, not its name.** `execute_entry_blocks`, `execute_exit_blocks`,
  `execute_entry_closures` and `execute_exit_closures` are generic over the machine's policy and take
  `Option<P::State>` where they took `state_id: &str`: call `execute_entry_closures::<MyPolicy>(&mut blocks,
  Some(MyState::Running))` where it was `execute_entry_closures(&mut blocks, "running")`, and pass `None` for a
  block of no state.
- **A record's `module_path` and `line` are the adapter's.** A logger that filtered the runtime's records by
  `module_path` (`sce_rust_runtime::invoke`, `sce_rust_runtime::engine`) sees `sce_rust_runtime::log_seam::facade` for
  every one; filter by the target `sce` and the level, or install a sink and read the event's number.
- **A device may keep its records without text.** A crate that asks for the runtime's `log-sink` feature, with or
  without `std`, installs a `LogSink` once (`sce_rust_runtime::log_seam::set_sink`) and is handed each record as
  its event's number, its level and its typed values; a `state` or an `event` value is the machine's `StateId`
  or `EventId`. The text is read on a host from `backends/rust/runtime/sce-runtime.log-catalog.json` of the pin the
  device was built at, and the names from the machine's name table. With a sink installed the `log` facade is
  handed none of these records.
- **Each generated Rust machine has a name table beside it.** `sce-codegen generate -l rust` writes
  `<machine>.names.json` beside each machine it writes, a child machine's too. A consumer that commits its
  generated tree commits it; one that lists the files a generation writes (a build rule's declared outputs) adds it.
  A regeneration that no longer writes it removes it, as for every generated file.
  value holds. A value that places one elsewhere writes octets that decode to another value, which the codec's encode
  refuses; the next section says how.

## A value that reads to the end before another read is refused by the encode (ADR 0102, amendment of 2026-12-22)

Landing: the commit that adds this section. No byte a codec reads or writes for a value it accepted before changes.

- **A new refusal, `read-to-end-not-last`.** The encode refuses a value that places an element reading to the end of
  the frame before another read: an entry of a list or a chain read to the end where another entry or a read follows,
  or a body no `sce:length-from` bounds where a read follows. On Rust it is `CodecError::ReadToEndNotLast`; the enum
  is `non_exhaustive`, so a `match` keeps its wildcard arm. On C11 it is `SCE_FORGE_CODEC_READ_TO_END_NOT_LAST` (32)
  of `sce_forge_codec_status_t`; a `switch` over the status keeps its `default`.
- **Such a codec declares `sce:encode-may-fail="true"`.** A codec whose value can hold such a place and states that
  its encode is total is refused (`codec/undeclared-encode-refusal`); declare it on the root.
- **Every backend prints the test** on every codec a value of which may read to the end, which a codec that holds it
  asks: `{Codec}Wire::reads_to_end(src)` on Rust, `{codec}_reads_to_end(src, ctx)` on C11.
- **A backend that cannot print it refuses such a codec by name** (`generate/unsupported-feature`, naming the
  element), and every codec or document that holds it: one that keeps the template's encode for a form its printer
  does not lower, or one whose test would read the element off a group.
- **A chain that ends with the frame is its codec's last read.** A field or a variant after a
  `<sce:tlv-chain>` without `terminate-on` (or with `terminate-on="exhaust-or-depth"`) is refused at its
  `terminate-on` (`validation/attribute-rule-violated`); end the chain on a flag of its entries
  (`terminate-on="entry-flag"`) or declare it last.
## A Rust view that keeps a chain's entries is read in place, each entry kept in its field (ADR 0227, amendment of 2026-12-22)

Landing: the commit that adds this section. No byte a codec reads or writes changes, no refusal changes, and no field
of a view changes its type or its value. Generate the views again.

- **A view that keeps an entry of a chain (`<sce:known keep="...">`) is read into the place its caller names where it
  stands.** Its `read_into_with` writes each field into `_out` and its walk keeps each entry in its kept field
  there; it no longer stores a value read whole (`*_out = Self::read_with(cursor, _hook);`). Its `read_with` is
  that read into its default, as for a view that holds a variant or an embedded body. Code that calls either reads
  what it read before.
- **An arm or a gated body of such a view is read where its place stands.** Where the place holds another arm, the arm
  is first made holding the body's default and read into, as for every body read in place (ADR 0227, amendment of
  2026-12-13). A destination read into frame after frame that holds the arm already is read into with no default.
- **`Kept::keeping` takes borrows of the slots:** `&mut [&mut Maybe<E>]` where it took `&mut [Maybe<E>]`. Only
  generated code calls it. A keep built by hand hands `slots.each_mut()` where it handed `slots`, and reads its
  array of slots after the walk as before:

  ```rust
  // Was: let mut keep = Kept::new([]).keeping(&mut slots);
  let mut borrowed = slots.each_mut();
  let mut keep = Kept::new([]).keeping(&mut borrowed);
  ```
## A build script builds for its target's class, and no value passes the stack (ADR 0086, amendment of 2026-12-22)

Landing: the commit that adds this section. A machine generated with a deployment, or by `sce-codegen generate`, keeps
the storage it had. What changes is a machine a build script generates without naming a class, and which documents
are accepted.

- **`compile_scxml` builds for the class of Cargo's target.** `sce_build::compile_scxml`,
  `compile_scxml_with_derives` and `compile_scxml_with_host_processors` name no class, and generated `Inline` before.
  They now read the target Cargo builds the crate for (`CARGO_CFG_TARGET_OS`): on a hosted target (Linux, macOS,
  Windows, Android, wasm and every other with a system) the machine keeps every text, byte string, list and map it
  holds on the heap, so `<Machine>Storage` is `::sce_rust_runtime::portable::Heap`; on a target with no system or an
  RTOS (`target_os` `none`, `espidf`, `nuttx`, `rtems`, `solid_asp3`) it stays `Inline`.
- **What stops compiling.** A host that names the machine's storage as `Inline` where it builds a value the machine
  takes (`SceString<16, Inline>`, `<Schema>Payload<Inline>`) names `machine::<Machine>Storage` instead, which follows
  the class, or converts with `into_storage::<R>()` and `From` (ADR 0086 §16.3, item 3). A host that keeps the
  machine `Inline` on a hosted target, as it did, states it:
  `sce_build::compile_scxml_for_class(files, PlatformClass::Mcu)`. A build script that named `Ap` to avoid a stack
  overflow may keep the call or return to `compile_scxml`; both generate `Heap` on a hosted target.
- **A payload past the stack is refused by name.** The payload of each event a machine's typed channel carries is
  held whole by every raise, inject and lift, and is measured, at least, as what it reserves in place; one past the
  stack budget is `codegen/inline-value-over-stack-budget`, which names the payload, its largest field with its type
  and bytes, and the budget, and no machine is written. The budget is the deployment's `platform.stack_budget`
  (bytes), and 2 MiB where none is stated: the stack a thread a hosted Rust program spawns is given (`std::thread`
  with `RUST_MIN_STACK` unset, a tokio worker). The repair is one of: keep the collections on the heap
  (`platform.class: ap`, `--platform-class ap`, `compile_scxml_for_class(.., PlatformClass::Ap)`), lower the bounds,
  or state the stack the machine's threads have.
- **A machine past the stack has no by-value constructor.** A machine that reserves more in place than its stack
  budget is generated, as before, but without the constructors that return it by value: `new`, `new_simulated`,
  `new_with_session_id`, `new_with_checked_session_id`, `new_with_identity`, `open`, `open_with_identity`,
  `new_const` and their `_simulated` forms, `Default`,
  and `restore_with` and `restore` of its persisting trait. A host that called one gets a compile error that the
  function does not exist (`E0599`; `E0277` for `Default`). It builds the machine where it lives instead:
  `Engine::new_boxed_with(|slot| Ok::<_, ()>(<Machine>Policy::new_in_place(slot)))` in place of
  `Engine::new(<Machine>Policy::new())`, `new_with_session_id_in_place(slot, id)` in place of
  `new_with_session_id(id)` (its refusal is the initializer's error), `new_with_identity_in_place(slot, id,
  incarnation)` in place of `new_with_identity(id, incarnation)` (the form a `wasm32-unknown-unknown` host, which
  has no randomness the runtime reads, builds it by), `Engine::new_in_place_with` for a slot the
  host places itself (a `static` of the machine is such a slot: a `MaybeUninit` written once as the program
  starts, in place of `Engine::new_const(<Machine>Policy::new_const(id))`), and `restore_boxed` or
  `restore_in_place` in place of `restore_with`. A machine that fits
  keeps every constructor. Before this change the default budget did not exist, so a machine of `Inline` storage
  over 2 MiB that a host built by value is the one to move; on a hosted target a build script now generates `Heap`,
  whose machines rarely pass it.
- **A deployment may state the stack its threads are given**: `platform.stack_budget: <bytes>` beside `class` and
  `os`. Zero is refused where the deployment is read. A platform whose threads have more than 2 MiB states it to
  keep the by-value constructors of a larger machine; one whose threads have less (a microcontroller's, a Windows
  main thread's 1 MiB) states that, and is then held to it.

## A Rust view keeps the body of a kept identity as its codec's view (ADR 0180, D6, amendment of 2026-12-22)

Landing: the commit that adds this section. No byte a codec reads or writes changes, and no verdict. Generate the
views again.

- **A field kept as a body's view changes its type.** An identity whose `<sce:known>` states `keep` and `body` and no
  `feature` is kept as the view of its `body` codec: the field is `Maybe<{module}::{Codec}View>` where it was
  `Maybe<{EntryCodec}View>`. Code that read the entry and then read its body reads the field:

  ```rust
  // Was: the entry, its body read again by its codec.
  let stamp = view.timestamp.as_option().map(|entry| entry_body_timestamp(entry));
  // Now: the body's view, read once by the walk.
  let stamp: Option<&CodecZenohTimestampExtView<'_>> = view.timestamp.as_option();
  ```

  Which entry is kept does not change: the last one of the identity under `repeat="last"`.
- **An identity under a `feature` keeps its entry,** as a field of the parts is only an identity kept in every build
  (`tail`, ADR 0180, amendment of 2026-12-18). The type of a kept field therefore depends on whether its identity
  states a `feature`. Adding or dropping `feature` on an identity that states `keep` and `body` changes the field
  between `Maybe` of the body's view and `Maybe` of the entry's view. An identity with `keep` and no `body`, or whose
  body only an admission set reads, keeps its entry as before.
- **An observer's read keeps no body.** This is a change of behaviour. A read from `SceCursor::observing()` reads no
  body, so a field kept as a body's view is none in it, where it held the entry. An observer that needs the entry
  reads it from the chain's list (`view.extensions.iter()`). A participant's read keeps the body as above.
- **A set that reads the body by another codec.** Where the reader's set names another codec for a kept body
  (`<sce:body chain=".." id=".." codec=".."/>`), the body is read by the set's codec and shown to the hook as
  before, then read again by the document's codec for the field. Where the document's codec refuses it, the field is
  none and the frame is read.
- **Such a codec is printed in a build that makes tables.** No table keeps a body, so the codec's unit says why: "the
  chain `..` keeps the body of the identity `..` as its view (keep="..")". Every build reads and writes it by its
  printed body. A build that lists it as a table (`ColdCodecs::Tables`) generates it printed, as it does a chain
  placed by identity.
- **`Kept` takes a keeper of bodies as its sixth type, and `ChainHook::walk` takes it** (replaced by the next section).
  `Kept<'n, E, K, J, F, B = NoBodies>`; `.keeping_bodies(keeper)` makes `B` the keeper's type, which implements `KeepsBodies<'f, H>`. A
  generated read binds its keep as `Kept<'_, E, K, _, _, _>` where it keeps a body. An override of `ChainHook::walk`,
  and every call of `walk_chain_with`, names the new parameter:

  ```rust
  // Was:
  fn walk<W, A, const K: usize>(
      &mut self,
      reader: &mut SceReader<'f>,
      rule: ChainSiteRule<A>,
      keep: &mut Kept<'_, E, K, impl Judge<E>, impl HoldsFirst<E>>,
  ) -> u32
  where /* as before */
  {
      walk_chain_with::<W, Self, A, K>(reader, self, rule, keep)
  }

  // Now: the keeper of bodies is the keep's sixth type, inferred at the call.
  fn walk<W, A, const K: usize>(
      &mut self,
      reader: &mut SceReader<'f>,
      rule: ChainSiteRule<A>,
      keep: &mut Kept<'_, E, K, impl Judge<E>, impl HoldsFirst<E>, impl KeepsBodies<'f, Self>>,
  ) -> u32
  where /* as before */
  {
      walk_chain_with::<W, Self, A, _, K>(reader, self, rule, keep)
  }
  ```

  `KeepsBodies` and `NoBodies` are in `sce_forge_runtime::codec`. A walk written by hand that keeps no body hands a
  keep made by `Kept::new`, whose keeper is `NoBodies`, and needs nothing else.

## A Rust `CodecError` holds no field: the rule that refused a tag is `refused_rule()` (ADR 0100 §8 and ADR 0138, amendments of 2026-12-25)

Landing: the commit that adds this section. No byte a codec reads or writes changes, and no frame is refused that was
read, or read that was refused. Generate the codecs again: a codec that states a `<sce:refuse>` calls `refuse_tag`, and
a set's bodies answer `RefusedFor`.

- **`CodecError::TagRefused` is a variant of no field.** A `match` on `TagRefused { rule }` or `TagRefused { .. }` is
  `TagRefused`, and the ordinal of the rule is asked of what the frame was read from:

  ```rust
  // Was:
  if let Err(CodecError::TagRefused { rule }) = Message::decode(&mut cursor) { count(rule); }
  // Now:
  if let Err(CodecError::TagRefused) = Message::decode(&mut cursor) {
      if let Some(rule) = cursor.refused_rule() { count(rule); }
  }
  ```

  `SceCursor::refused_rule`, `SceReader::refused_rule` and the `refused_rule` of `Records` and of each generated
  `{Codec}Records` answer it. It is `None` where something else refused the frame, and the next frame read from the
  cursor replaces it, as it replaces what `refused()` answers.
- **The rule of a tag refused in an entry's body** is the same `refused_rule()`, where `refused()` answers the entry,
  its `why` being `Refusal::MalformedBody(CodecError::TagRefused)`.
- **Code written by hand that refuses a tag** calls `reader.refuse_tag(rule)` where it called
  `reader.fail(CodecError::TagRefused { rule })`, and `Err(cursor.refuse_tag(rule))` where it answered the error itself
  from a cursor.
- **A hand-written `ChainBodiesShown::read`** answers `Result<(), RefusedFor>`, what `read_known_body` answers:
  the entry's `why`, a `Refusal` as before, and the `rule`. An arm that maps the answer of `read_known_body` changes in
  its signature alone.
- **`CodecError` is one byte again,** and so is `Option<CodecError>`: a build whose documents state no refusal has
  nothing else to change.

## A Rust view hands its walk the places of the bodies it keeps (ADR 0225, D7, tenth amendment)

Landing: the commit that adds this section. No byte a codec reads or writes changes, no verdict, and no field of a view:
what the section above says a field holds stands. Generate the codecs again, with the runtime of the same commit: the
views and the set's bodies name types of it that are new, and the runtime no longer has those the views named before.

- **Which bodies a view keeps is data, not a type of its own.** Before, each view that keeps a body had a keeper type,
  `{Codec}{Chain}Kept`, and the walker `walk_chain_with` had an instance for each. Now the set's bodies state one type
  (`ChainBodies::Keeps`), and what a view keeps asks for no walker of its own, so an image that reads chains that keep
  bodies holds fewer walkers; by how many bytes it shrinks is for its consumer to measure.
  Nothing in a program that calls the generated reads changes.
- **An override of `ChainHook::walk` takes the keep's sixth type from the rule's admission,** and
  `walk_chain_with` loses the parameter it inferred:

  ```rust
  // Was:
  fn walk<W, A, const K: usize>(
      &mut self,
      reader: &mut SceReader<'f>,
      rule: ChainSiteRule<A>,
      keep: &mut Kept<'_, E, K, impl Judge<E>, impl HoldsFirst<E>, impl KeepsBodies<'f, Self>>,
  ) -> u32
  where /* as before */
  {
      walk_chain_with::<W, Self, A, _, K>(reader, self, rule, keep)
  }

  // Now:
  fn walk<W, A, const K: usize>(
      &mut self,
      reader: &mut SceReader<'f>,
      rule: ChainSiteRule<A>,
      keep: &mut Kept<'_, E, K, impl Judge<E>, impl HoldsFirst<E>, KeepsOf<'_, 'f, A>>,
  ) -> u32
  where /* as before */
  {
      walk_chain_with::<W, Self, A, K>(reader, self, rule, keep)
  }
  ```

  `KeepsOf` is in `sce_forge_runtime::codec`. `NoBodies`, `keep_entry_body` and `KeepsBodies`' `KEEPS`, `SLOTS` and
  `keep` are gone. A keep made by `Kept::new` keeps no body, as before.
- **A hand-written `ChainBodies`** states what the views keep its bodies in, and its reads are handed it. One whose
  chains keep no body states `()`:

  ```rust
  impl ChainBodies for Bodies {
      // READS, CODECS and NUMBERS as before.
      type Keeps<'n, 'f: 'n> = ();
      fn judge<'n, 'f: 'n>(
          number: u8,
          reader: &mut SceReader<'f>,
          _keeps: &mut Self::Keeps<'n, 'f>,
          _keep: KeepBody,
      ) -> bool {
          match number { 0 => judge_known_body::<BodyWalk>(reader), _ => false }
      }
  }
  ```

  `ChainBodiesShown::read` is `fn read<'n>(.., keeps: &mut Self::Keeps<'n, 'f>) .. where 'f: 'n`. `judge_entry_body`,
  `read_entry_body` and a walk written by hand that calls them hand it on; `body_step`, which keeps no body, is called
  as before.
- **`KnownBody` gains `by_document`,** the number of the codec the document reads the body by, beside `number`, the
  codec the reader's set reads it by.

## A Rust read names its chains' admission as a type (ADR 0225, D7, ninth amendment)

Landing: the commit that adds this section. No byte a codec reads or writes changes, and no verdict. Generate the
codecs again. Amended 2026-12-23: the straight read is chosen by the type of the read's admission, not by a test of
the reader's set at run time, so an image whose reads all name the document's set links no walker.

- **A read by the document's own set names it.** A read that wants the straight read names the admission of its
  chains as a type, on the cursor it reads the frame from. The read's hook is handed to the read wrapped as a
  `JudgedBy` of the admission, which every generated `{Codec}Hook` accepts:

  ```rust
  // Was: the chains judged by the set the cursor carries, by the walker.
  View::decode_with(&mut cursor, &mut view, &mut hook)?;
  // Now, by the document's own set, each chain read straight:
  cursor.read_frame_by(ByDocument, &mut hook, |reader, hook| {
      View::read_into_with(reader, &mut view, hook)
  })?;
  // Or by a set named at run time, by the walker:
  cursor.read_frame_by(BySet(&SET), &mut hook, |reader, hook| {
      View::read_into_with(reader, &mut view, hook)
  })?;
  ```

  `Admission`, `ByDocument`, `BySet` and `JudgedBy` are in `sce_forge_runtime::codec`. The read judges by the
  admission's set whatever set the cursor carries. `ByDocument` holds no set, so handing it one does not compile. A
  build that reads by the document's set in one configuration and by a set named at run time in another picks the
  type with a `cfg` of its own (`type ReadAdmission = ByDocument;` or `BySet`), and builds the value beside it.
- **Which walk an image links.** A read by `ByDocument` walks every chain by the straight read: held in place at a
  site of a codec the build declares hot (`InlineDecode::Codecs`), whose rule is printed as
  `ChainSiteRule<Straight<A>>`, and by one instance out of line at every other site. A read by `BySet`, an
  observer's read and a read whose hook is not wrapped walk by `walk_chain_with`. An image whose every read names
  `ByDocument` holds no `walk_chain_with` and no `ChainAdmit::admit_judged`. Which entries are kept, shown and
  refused does not change. Of two entries of one identity the last is kept under `repeat="last"`, and the second
  refuses the frame under `repeat="refuse"`, as before.
- **A hook that names a walker of its own keeps its text.** `ChainHook::walk`'s signature does not change, and the
  walk it provides is the walker. At a hot site an override is handed `ChainSiteRule<Straight<A>>`, which its
  generic `A` covers. A read that wraps the hook in `JudgedBy` walks by the admission and not by the override.
## The judge of seams reads its manifest from `--root` and asks no Git (ADR 0238, step 2)

Landing: the commit that adds this section. No generated byte and no library changes. What changes is where
`sce-codegen formal seams` reads a manifest's files from, and what it admits there.

- **Every path of a seams manifest is from `--root <DIR>`**, the current directory when the option is absent, where it
  was from the root of the Git work tree holding the manifest. A run from the repository's root is as before; one from
  another directory adds `--root`.
- **Declare each directory a C11 body's headers are in.** A C11 body is compiled in a copy that holds its own directory
  and the directories `include` names, so a header it reached by a path beside those (`#include "../x/y.h"`) needs that
  directory in `include`. A directory of `include` that holds no file is refused.
- **A Rust body is built from files under the root.** A dependency by a path, a `#[path]` or an `include_str!` that leads
  out of it is refused (`formal/declaration`), and so is a file a source includes by a variable of the environment
  other than `CARGO_MANIFEST_DIR` and `OUT_DIR`. A path a macro of the source assembles is not found by the judge, and
  the body then does not build there: write the path in the `include_str!` itself.
- **Every discharge is judged once more.** The cache's keys no longer hold where the checkout stands, so no record kept
  before is found.
## A codec, a unit of the test profile and a Rust statechart take `--extern` (ADR 0174, amendment of 2026-12-22)

Landing: the commit that adds this section. Every generated Rust codec changes, so a consumer regenerates. What a
codec reads and writes does not change, and nor does what it holds.

- **Every Rust codec unit now defines `pub const SCE_DOCUMENT_DIGEST: u64`**, as an enum, an event schema and an
  algorithm unit do. Two codec units in one Rust module (two `include!`s in one `mod`) now define it twice (error
  E0428). Give each unit a module of its own, as the generator does.
- **`generate -l rust --extern <codec>=<module>` is taken for a codec.** A codec that embeds, repeats or dispatches
  to the codec names it by the module given (`point_pair=::codecs::point_pair`), and a `--with-imports` run writes
  no copy of it. The importer asserts at compile time that the unit there carries the digest of the document it was
  generated against.
- **Map every document a mapped codec imports, too.** The unit at the path names its own imports in its own crate.
  A copy written beside the importer would be a second type for one document.
- **On C11, C++, Go, Kotlin, Python and Swift, `--extern` naming a codec is refused with
  `generate/unsupported-feature`**, and the message names the lane. Before, every lane refused it with
  `generate/extern-not-importable`.
- **A Rust test template and a Rust test configuration take `--extern`.** They name each type of a mapped document by
  its path, and a configuration's codec door names each mapped codec it crosses by its path. Each unit holds every
  mapped unit it reaches to its digest. A unit of the test profile on any other lane refuses the mapping with
  `generate/unsupported-feature`, naming the lane, at the import that reaches the document.
- **`generate -l rust --extern <document>=<module>` is taken for a statechart**, as `-l cpp` is. Each import line
  of a mapped document names the module, `--with-imports` writes no copy of the unit, and the machine's module
  holds each unit it reaches to its digest. On C11, Go, Kotlin, Python and Swift a statechart refuses the mapping
  with `generate/unsupported-feature` as before; the message now names the lanes that take it.
- **A library caller of `generator::generate_rust_within`** passes the units as its last argument:
  `&forge::extern_unit::ExternUnits::default()` for none.
## A refused envelope of a store binding is told to its sender: `sendRefused` (ADR 0116, amendment of 2026-12-25)

Landing: the commit that adds this section. `stdlib/engine/error_reason.scxml` gains `sendRefused` (86) and
`stdlib/mesh/pattern_kind.scxml` gains `sendRefused` (24), so every tree generated from either is regenerated.

- The `ErrorReason` of every engine has a member more, `SendRefused` (`sendRefused`, a communication code), and
  `PatternKind` one more in the Rust, Kotlin and Swift Mesh cores. A `match` or `switch` over either without a default
  arm gains a case. The C++ `kReasonCodeTable` has 21 rows; the C++ `PatternKind` does not change.
- Rust `Signal` has a variant more, `SendRefused`, and `Signal::send_id` answers the send a row is of.
  `Router::refuse_stored` and `Endpoint::refuse_stored` refuse an envelope read from a queue, for a `StoredRefusal`.
- A document that sends to a machine bound over the store may be raised `error.communication` with `reason`
  `sendRefused` (SCE_MESH.md section 16.7, row 21), `_event.sendid` the send's id. A document that treats every
  `error.communication` alike needs no change.
- On a binding that is not over the store, an envelope of pattern 24 is dropped.
- A Rust pool with `sessions.position_from` judges what a machine bound over the store sends it by the same field as a
  request: it holds the envelope until its reader has passed the position, and refuses one that will not come. An
  envelope whose data hold that field for another meaning is now read for a position.

## The host tells the policy the position a session took in (ADR 0116, amendment of 2026-12-25)

Landing: the commit that adds this section, Rust alone.

- `took_entry` is a method of `Engine` and no longer of `EngineState`: a host that names a call for a followed entry
  itself calls `engine.took_entry(journal, position)` as before, on the engine. The pool and `Served` do.
- `Engine::restore_position` hands a restored machine the greatest position its host kept beside the saved state.
  `StatePolicy::took_position` and `SessionMachine::restore_position` are defaulted, so a policy and a session machine
  written by hand compile as they are.
- A pool hands a session a journal entry in a run of its own: what was posted to the machine, what came due and what its
  endpoint held for it run first, and the entry then waits where they left the state that takes its journal (ADR 0243,
  D5). A hand-written `SessionMachine` sees one more `run` with no calls before an entry.
- A `sce-static` document of the Rust lane may read `_x.position`, the greatest position of the entries its session has
  taken in, a `uint64` (docs/SCE_ACCEPTED_SUBSET.md section 2.15). A machine whose document reads none is generated as
  before.

## A durable client is handed every envelope of its outbox (ADR 0109, D10, amendment of 2026-12-25)

Landing: the commit that adds this section, Rust alone. No name and no signature changes: a defect is gone.

- **Affected** is a server on `sce-rust-mesh` with the feature `https` that accepts a binding of `receipt: durable` and
  hands `Pool::outboxes` to `HttpsServer::keep_outboxes`, at every commit from `fe45b5bce5`, which brought both, to the
  one before this. Under `receipt: transport`, the default, there is no outbox and nothing was lost this way.
- **What was lost** is an envelope the store already held for a client. The process could be told of an entry of the
  client's outbox before the one ahead of it: two sessions sent to the client, and the threads that wrote them told
  their writes in the other order, or another process on the same store had appended the one ahead. An exchange answered
  then carried the later entry alone, the client acknowledged its number, and the store deleted both.
- **How it showed**: by no error on either side. The client never took the envelope, so an invocation it made ended at
  its deadline though the server had answered, or an event it was sent did not come. On the wire the response's
  `Sce-Mesh-First` stood more than one above the request's `Sce-Mesh-Ack` with no `PoolError::OutboxExpired` reported
  for the client.
- **To do**: move the pin and build again. What was deleted is in no store, so it is not sent after the move: a session
  whose client must not miss it sends it again, as after an entry that expired.
- **A host that reads the outbox itself** calls `Outboxes::open` before each exchange, as `HttpsServer` does, since it
  now also reads an entry the process was not told of. `Outboxes::response` and `Outboxes::entries` answer up to the
  first number that is missing, so either may be empty while `Outboxes::holds` answers true.
## A JSON text is read to 64 levels, and a delivery past it is refused: `tooDeep` (ADR 0087, amendment of 2026-12-25)

Landing: the commits that hold this section's change, one for each runtime.

- **A delivery that nests past 64 is refused whole**, on every runtime: an event's data whose text opens an object or an
  array inside 64 others, a container under a key the schema does not declare included. Before, such a text was read, or
  ended the process, by the runtime and its stack.
- **What a machine does with one**: it takes no transition for the event and reads none of its data. A document with a
  transition on `error.execution` takes that event in its place, as for any data its schema does not fit:
  `_event.data.reason` is `payloadRefused` and `_event.data.detail` ends in `the event's data opens a container deeper
  than the 64 levels a JSON text is read to` (on C11 the same without the number). A document with none stays where it
  was, and nothing says why. The code `tooDeep` (3), the bound 64 and the pointer to the container are on the refusal a
  host reads from the runtime itself (Rust `PayloadRefusal`), not in the event.
- **Who is met by it**: a sender that carries a value of a shape no schema bounds, such as a tree under a key the
  receiver steps over. It sends that value as a text of its own, in a `string[N]` field. A type a schema declares cannot
  nest so deep (below). An event that waits in the external queue of a state an earlier build saved is judged when the
  restored machine takes it, so it may be refused then. A text that nests past 64 and is not JSON either was refused as
  `notJson` and is now `tooDeep`.
- **A Rust pool keyed or positioned by a field** refuses a request whose data nests past 64 as it refuses data that is
  no JSON, telling its sender `its data is nested deeper than the 64 levels a JSON text is read to`.
- **Every reader of JSON in a runtime holds the same bound**: a saved state, a checkpoint, a journal page, a session
  key and a journal position. Rust `json::parse` answers `JsonError::TooDeep { bound }`, Kotlin `Json.parse` throws
  `Json.Error.TooDeep` and Swift `parseJSON` `JSONError.tooDeep(bound:)`: a `match`, `when` or `switch` over those
  errors without a default arm gains a case. The bound is named `json::MAX_DEPTH` (Rust), `Json.MAX_DEPTH` (Kotlin),
  `jsonMaxDepth` (Swift), `JSONMaxDepth` (Go), `JSON_MAX_DEPTH` (Python and the Interpreter's library),
  `JsonText::MAX_DEPTH` (C++) and `SCE_JSON_MAX_DEPTH` (C11, as it was). A checkpoint is read one level deeper and a
  trace three, the levels they put around what they hold; a C11 trace is read to 64 in all, so it holds a value of 61.
- **A save refuses a state no restore would read.** A variable stands two levels inside a saved state, and each running
  child session nests its state three levels deeper: a machine whose saved text would nest past 64 refuses the save
  with the runtime's state refusal, and runs on. A host that saves on a schedule reports it as it reports any other
  refused save.
- **A type that nests past the bound is refused when it is generated**, with `validation/attribute-rule-violated`
  naming the field or the variable: an event schema whose field nests more than 63 (it stands in the payload's own
  object), a statechart variable of more than 62, and a record whose description a runtime could not read. Such a
  document generated before; no delivery or no saved state of it could be read now, so it is refused where it is
  written.
- Untyped event data (a machine with a script engine) past the bound is no JSON to any runtime, so `_event.data` is the
  text, its white space normalized, as for any other text that is no JSON, and no error is raised: an expression that
  reads a member of it finds none. On the Lua engines an author's `JSON.parse` reads by the same reader and answers
  nothing for such a text. On QuickJS and Rhino an author's `JSON.parse` is the script library's, and is not bounded.
## A flag names a bit a frame holds, and a variable-length carrier is held by its flags (ADR 0102, amendment of 2026-12-25)

Landing: the commit that adds this section. No codec of the repository changes a generated byte.

- **A flag past the bits a frame holds of its carrier is refused** (`validation/attribute-rule-violated`, at the flag's
  `bit` or `width`): bit 62 or 63 of a `uint64` whose `sce:bit-size` is `quic-varint`, which that encoding does not
  carry, and a bit past a fixed `sce:bit-size` narrower than the `sce:type`. Such a flag read clear in every frame, and
  one a value set was refused by the encode or left out of the frame. Remove the flag, or widen the carrier. A `width`
  so large that its end is past 2^32 is refused as any other too wide, and is no longer taken for a narrow one.
- **A flag of `width="64"` is the whole of its carrier.** The code generated for it read and wrote no bit.
- **A flag of a carrier wider than a byte is read where the carrier holds it, on every backend.** Three were wrong, and
  the code generated for a carrier of eight bits is unchanged:
  - Rust did not compile where a body takes a flag of such a carrier as its input or its tag.
  - C++ cleared the upper half of a `uint64` carrier with the setter of its flag at bit 31.
  - Kotlin read a length, an input or a tag past bit 31 of a `uint64` as other bits of it, and the accessors of a flag
    of more than one bit of a `uint32` or a `uint64` did not compile.
- **`<sce:flags>` on a `sce:bit-size` of `tail` is refused** the same way, at the `sce:bit-size`: octets are no number,
  and no backend had a carrier to read there.
- **A codec whose flags name every bit of a `vle` or a `quic-varint` is a message type.** Its record view holds each flag
  the encoding does not derive as a field of its own, as for a carrier of a fixed size. A port type that names such a
  codec was refused with `generate/unsupported-feature`. A `vle` holds the bits of its type, and a `quic-varint` those
  of its type and sixty-two at most; a carrier of a derived flag with a bit no flag names is refused as before.
- **A codec that presents a one-bit flag of a `vle` or a `quic-varint` carrier takes that flag from a chain that holds
  it**, as one of a fixed carrier does: its unit gains the type of the flags a parent sets (`{Codec}Overrides` on Rust)
  and the forms of its encode that take one. A Rust type that implements `{Codec}Write` of such a codec by hand
  implements `write_form_in`, by which `write_form` is now provided. A chain whose entries end on such a flag was
  generated naming a member its entries did not have; it now has it. Every other function a consumer calls keeps its
  name and its arguments, and a frame that uses none of this has no call more to its body: the form without an override
  is a forward that hands the one body an override with nothing set, which the body tests once for each such flag. The
  head of such a codec is written by its own function, and no longer by one the codecs of its set share
  (docs/adr/0225, D5).

## A length the encode derives is held to the bits of its field (ADR 0065, amendment of 2026-12-25)

Landing: the commit that adds this section. No codec of the repository changes a generated byte.

- **The number a bounded embed derives (`sce:length-from`) is held to the `sce:bit-size` of the field that takes it**,
  where that is fewer bits than its `sce:type`. It was held to the type, so a body of 2^24 bytes behind a `uint32` of
  24 bits was written with a length of zero. The encode now refuses it with `LengthOutOfRange`, on every backend.
- **A codec of that shape whose embedded codec may be longer than those bits say, and which states no
  `sce:encode-may-fail`, is refused** (`codec/undeclared-encode-refusal`, at the length's field). Give the field as
  many bits as the body's largest frame needs, bound what the body holds, or state `sce:encode-may-fail="true"`.
- **The same holds of a length or a count in a signed field of fewer bits than its type**, whose top bit is its sign:
  the content is bounded by the bits, the sign among them, and the encode refuses the half the field reads as negative.
- A field as wide as its type is unchanged, and so is a length or a count in an unsigned field: the type of what it
  measures was already held to the bits that carry it.

## An arm of a variant is held to the bits of its tag (ADR 0100, amendment of 2026-12-25)

Landing: the commit that adds this section. No codec of the repository changes a generated byte.

- **An `<sce:arm value>` past the bits its tag is read from is refused** (`validation/attribute-rule-violated`, at the
  arm's `value`): the bits of the flag a `tag="carrier.flag"` or a `<sce:peek-byte>` names, a byte for a tag the caller
  supplies, and for a tag that is a whole field the bits a frame holds of it, which a fixed `sce:bit-size` may make
  fewer than its `sce:type` has. No frame reached such an arm, and its encode wrote the tag of another. Give the arm a
  value of those bits, or widen what the tag is read from.
- **The tag of a fixed field narrower than its type has the values of its bits**, where it had those of its type:
  - A variant whose arms name every one of them needs no `<sce:default>`, and one that has it is refused
    (`codec/variant-default-unreachable`).
  - The default arm holds a tag of those bits. A backend that checks the tag a default arm is made with
    (`{Codec}UnknownTag` on Rust; Go, Kotlin, Python and Swift) refuses one past them, as for a tag that is a flag.
- **An arm of a `uint64` tag whose `value` is past 2^63 - 1 is generated for Kotlin and C as for the others.** Kotlin
  wrote it as a `Long`, which has no such literal, and did not compile; C wrote a constant without a suffix, which a
  compiler warns of. An arm of a smaller value is generated as before.
- **An identifier past the bits of a chain's `entry-id` is refused** where a predicate, an `<sce:entry-flag-bind>` or an
  `<sce:known>` looks for it, for an entry's field narrower than its type as for any other. It was never found.

## A number the bits of its field do not hold is refused (ADR 0095, amendment of 2026-12-25)

Landing: the commit that adds this section. Of the repository's codecs, `codec_subbyte` and
`codec_optional_field_attributes` change.

A codec is one of these where a field of its value has a `sce:bit-size` of fewer bits than its `sce:type`: an integer,
a `<sce:flags>` carrier, or an open enum in fewer bits than its `sce:underlying-type`. A field of a closed enum, one
the document fixes, and a length, a count or a tag the encode derives are none of them, and neither is a `vle`. A codec
with no such field changes only through a codec it holds.

- **Its encode refuses a value the field's bits do not hold**, with `ValueOutOfRange`, before it writes a byte. It wrote
  the low bits, so 16 in four bits went out as 0 and -129 in a byte of an `int16` as 127. The bytes of every value the
  bits hold are unchanged, and so is the decode. A host that relied on the cut masks the value itself.
- **Such a codec, and each codec that holds one, declares `sce:encode-may-fail="true"`**, and is refused without it
  (`codec/undeclared-encode-refusal`, at the field). Where the field's bits are those of a type, `sce:type="uint8"` for
  eight bits, giving the field that type keeps the encode total instead; the type of its member changes with it.
- A codec that did not declare it before gets the signatures of one that does: `encode_to_vec` returns
  `Result<Vec<u8>, CodecError>` on Rust, where `encode` and `measure` answer `CodecError` too, and
  `std::optional<std::vector<std::uint8_t>>` on C++; `EncodeToBytes` returns `([]byte, error)` on Go,
  `encodeToByteArray` a `ByteArray?` on Kotlin, and Swift's encode throws `CodecError`. C11 and Python keep theirs.
  Its Rust parts lose their least value, `{Codec}Parts::VACANT`, which no codec whose encode can refuse has (ADR 0180,
  amendment of 2026-12-13), and a Rust codec that was written as a table is written as functions.
- **The runtimes of C++, Go, Kotlin, Python and Swift gain the error** Rust's and C's have
  (`CodecError::ValueOutOfRange`, `codec.ErrValueOutOfRange`, `CodecError.ValueOutOfRange`, `ValueOutOfRange`,
  `.valueOutOfRange`). A `when` or a `switch` over every `CodecError` names it, and a tree regenerated now is built
  with the runtime it came with.
- **Python refuses an integer where the value is made**, as before (`OverflowError`); its encode now refuses a number of
  an open enum past the field's bits.
- **An enum's variant past the bits of a field of the enum is refused** (`validation/attribute-rule-violated`, at the
  field's `sce:bit-size`): no frame could hold it. Give the field the bits of the enum's largest variant.
- **A `sce:range` on a signed field of fewer bits than its type is held to those bits**, as an unsigned one's was: an
  end past them is refused (`validation/attribute-rule-violated`).
- **C11, Go, Kotlin and Swift refuse by name such a codec whose encode they do not print from its plan**
  (`generate/unsupported-feature`, naming the field and the form that keeps it from the plan).

## A flag the arm of a body says is no field of a codec's record view (ADR 0102, amendment of 2026-12-25)

Landing: the commit that adds this section. A codec used as a message type of the test profile changes where it is one
of the two below, or holds one of them. No codec's own unit changes with its record view, on any lane, and nothing a
codec reads or writes does.

- **A codec that reads a body by a flag of its own header**, an import with
  `<sce:variant-dispatch flag="<carrier>.<flag>"/>` whose flag is outside the tag of the codec's own variant. Its record
  view loses the field `<carrier>_<flag>`, since the arm the body holds says it. **A template, a value redirect or
  an expression that names the field drops it.** A document that keeps it is refused as one that names no field is
  (`test-profile/record-fields`, `test-profile/message-read`, `expression/unknown-member`), and the message says that
  the encoding derives it and from what. The octets on the wire do not change: the encode wrote the arm's bits before,
  whatever the field said, so a template whose two statements agreed sends the frame it sent. One whose two statements
  disagreed sent the arm's bits, and now says so. A codec whose carrier is a variable-length integer had no record view
  before the section "A flag names a bit a frame holds, and a variable-length carrier is held by its flags", and has
  this one from the start.
- **A codec with a flag that only gated content, or only some of its arms, derive.** Its record view holds the field
  `<carrier>_<flag>` as an optional one: `Option` in the Rust record, `optional` in the types module. It is present where
  the value holds nothing that says the flag, and absent everywhere else. A template of such a value names it with a
  value or with `<sce:omit/>`; the door refuses a message that states the field beside what says it, or leaves it out
  where nothing does. For a flag a body is read by, the field was a plain number before; for a flag bound to an input a
  gated body says, and for a length or a count held in a flag whose content is gated, there was no field and the encode
  wrote zero.
- **The files that move** for such a codec: the unit of its record view (`<codec>_message`), the unit of the record of
  its catch-all arm (`<codec>_other`) where the flag is the body's, each template and component that names the view, the
  unit of the test configuration whose door carries it, and, in the TTCN-3 export, the types module, the behaviour
  module, the manifest and the witness. A test log and a trace that hold a value of the view lose the field too: record a
  trace again, or drop the field from its values.
- **A codec whose gate reads such a flag beside another** (`sce:present-if="header.a || header.b"`), or that binds an
  input of a body to it, is now said to have an encode that can refuse. A document that does not declare
  `sce:encode-may-fail="true"` is refused with `codec/undeclared-encode-refusal`: declare it.
- **A value redirect of a codec message** (`sce:value-redirect`) stores a part of its record view. It was refused with
  `test-profile/message-read` whatever part it named, though an expression of the branch read the same part.
- **A Rust caller of `codec_roles::classify_with`** no longer passes a list of import contexts: the dispatch of an
  import is read through `InputImports::declared`, which an implementation of the trait answers with the flag binds the
  trait's `flag_binds` answered before.
- **A Rust caller that takes `ExprError::UnknownMember` apart** finds a field `left_out` in it, the reason the message
  gives; its code, its candidates and its id are what they were.

## A server program is generated from the deployment (ADR 0238, step 7)

Landing: the commit that adds this section. A deployment that declares no server generates as before, and no generated
byte of a machine, a peer table or a codec changes. What is new is a key of deploy.yaml and an option, and what a
server written by hand may give up for them.

- **`servers:` on a device** declares the server programs its keyed pools are served by, and
  `sce-codegen orchestrate --deploy <deploy.yaml> --server <name> --language rust` writes one: its machines, its
  composition root `main.rs` and the JSON Schema of its configuration (docs/SCE_SERVER_DEPLOY.md, sections 2.6 and
  2.7). `--server` takes the documents from the deployment, so it stands beside no `--scxml`, `--forge` or
  `--document`.
- **To move a server written by hand**, declare it, give its crate `sce-rust-server` and the crates of its seams'
  bodies, compile the written directory as its binary, and put what its command line held in the configuration. The
  generated program keeps a machine's sessions in the store under the machine's name in deploy.yaml
  (`SqliteStore::of_machine`): a store whose sessions were kept under another name is read only by a machine of that
  name. A document that asks for what no generated server gives is refused (`mesh/codegen-server-unsupported`), and
  stays with its own program.
- **A library caller** fills `servers` of `mesh::deploy::DeviceConfig` (an empty map for none) and `server` of
  `SetDeployment` (`None`). `DeployError::InvalidServer` and `CodegenError::ServerUnsupported` are new variants of
  enums a caller may match on.
- **The list `--reads` writes names each file once, in plain components**: a path a deployment spells with `..` is
  listed folded, where it was listed as spelled.
- **`Pool::next_due_ms`** is the part of `Pool::next_wake_ms` that `Pool::due` and `Pool::expire` have work at, for a
  host that renews its leases and lets its idle sessions go on threads of their own, as the generated server does. A
  host that does all of it on one thread calls `next_wake_ms` as before.
- **The kit `sce_rust_mesh::session_conformance` holds a sixth function**,
  `a_delayed_send_is_made_at_its_due_and_never_before`. A `Subject` does not change. The function answers how many
  sends it held, which a test compares with twice what the subject's steps arm.
- **`sce_rust_relay_server::secret` is `sce_rust_crypto::secret_file`**, re-exported under its old name: no caller
  changes.

## The command line names the form of the cold codecs: `--cold-codecs` (ADR 0203, amendment of 2026-12-25)

Landing: the commit that adds this section. A run without the flag writes exactly what it did.

- `sce-codegen generate --with-imports --inline-decode-for <codec,..> --cold-codecs tables|printed|smaller` (Rust) gives
  what `ForgeCompileOptions::cold_codecs` gives a library caller: `tables`, still the default, `printed`, or `smaller`
  by the size model. A build that kept a program of its own for that option can call the command instead.
- `sce-codegen deployment` takes the same flag. Give it what the tree was generated with: a tree of `printed` states no
  layout, and its deployment holds no `unsafe impl`.
- Without `--inline-decode-for` the flag is refused, since a set that names no hot roots prints every codec.

## A run over a set that is refused writes nothing: `generate --with-imports`

Landing: the commit that adds this section. A run that succeeds writes the files it did.

- `sce-codegen generate --with-imports` writes its files together, once every document of the set is generated. It wrote
  each document's as it was generated, so a run that refused one left the files of the documents before it, new beside
  older ones of the rest. A build that generated into a scratch directory and moved the result for that reason needs
  neither.
- A write that the disk itself refuses (no room, no permission) can still leave some of the files written: the run says
  which file it could not write.

## A send under `<if>` or `<foreach>` counts for the deployment

Landing: the commit that adds this section. It concerns a machine generated with a `deploy.yaml` whose document sends to a
machine of the deployment, or answers one, under an `<if>` or in a `<foreach>`. The generated files of every other machine
are the same bytes.

The build read the actions a transition, an `<onentry>` or an `<onexit>` holds directly, and not what an `<if>` or a
`<foreach>` among them holds. What it now reads:

- **A target sent to only under control is wired.** Its machine had no route to it: no `<machine>_transport.h` and no
  peer table when it sent nothing else, and a router or a table without that peer when it did. What it sent reached no
  one. A machine that worked around it by a send of the same target in a state no run reaches may drop that send.
- **A document may be refused that was generated.** The target has no binding (`mesh/topology-unresolved-targets`): add
  it. The receiver takes no such event (`mesh/topology-uncovered-events`): correct the event, or add the transition. The
  transport does not carry the event's pattern (`mesh/topology-pattern-capability-violation`): change either. Each of
  these was lost at run time.
- **A C++ machine that answers under control is a server.** One whose every `service.response.X` or `field.notify.X`
  stands under an `<if>`, or in an `<initial>` or a `<history>`'s default transition, was not registered for `X`, and an
  answer raised there did not leave where the machine was registered by another. It now is, and each answer leaves, and
  a SOME/IP server names the method of each such event in its `server:` block, as for any other.
- **An unsubscribe under an `<if>` in `<onexit>` is the author's own**, so none is generated beside it, as none is
  beside one written directly.

## Native code under `<if>` or `<foreach>` needs its context object declared

Landing: the commit that adds this section. It concerns a document that declares no `<sce:context>` and whose native
code names an object, such as `hw.reset()`, under an `<if>` or in a `<foreach>`, or in a `cpp:` or `kt:` condition of
an `<if>` or an `<elseif>`. It is refused with `validation/missing-context`, as the same code directly in a transition
was. Before, the machine was generated and its source named an object nothing declares, which the host's compiler
refused unless something of that name was in scope there.

Declare the object: `<sce:context id="hw"/>`, with `cpp:type` and `cpp:include` for C++ code that is to name the type
rather than take it as a template parameter. The generated machine takes the object at its construction, as it takes
every context object, and the code reaches it through the machine.
