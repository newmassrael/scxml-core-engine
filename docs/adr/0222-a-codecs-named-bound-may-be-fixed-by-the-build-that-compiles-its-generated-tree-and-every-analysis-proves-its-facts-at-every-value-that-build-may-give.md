# ADR 0222 — A codec's named bound may be fixed by the build that compiles its generated tree, and every analysis proves its facts at every value that build may give

- Status: Accepted (2026-12-11, at a downstream consumer's request, under the owner's standing rule: the most
  long-term correct structure, textbook in its foundations, cost ignored; decided, not asked). The owner chose a new
  record amending ADR 0077 §8 over an edit of §8 itself.
- Date: 2026-12-11
- Requested by: a downstream consumer, 2026-12-11, that compiles one committed generated tree into two crates whose
  peers cap one length differently: zenoh 1.10.2 reads an encoding's schema with a `u8` length and caps it at 255
  bytes, zenoh-pico 1.10.2 reads it with a VLE length and caps it at nothing narrower.
- Amends: ADR 0077 §8 (a named bound is resolved once, at the parse): a document may instead declare a named bound of
  a byte string or a text fixed by the build that compiles the generated tree. ADR 0077 gains an "Amended by: ADR
  0222" line in this landing.
- Amended 2026-12-11 by ADR 0169's amendment of that date on the frame of a codec: D4's frame at the build is the
  term of the codec's limits, each limit the build fixes an atom of it (`largest_frame_term_at_build`), and the Rust
  constant is that term written where it is a number plus each such limit a number of times.
- Related: ADR 0065 (codec totality), ADR 0077 §7 (the wire bound and the storage capacity), ADR 0173 (a codec's
  largest frame), ADR 0118 D2 (a bound is an expression of named limits), ADR 0097 (generated code as build output).
- Scope: the codec model (`CodecField::max_size_at_build`, `CodecModel::build_limits`, `LengthBound::late`,
  `LateLimit`), the parser and the grammar (`<sce:build-limit>`), the review page, the forge-AST schema
  (pre-release), `codec_size`, `codec_totality`, the Rust codec generator and its template, and the refusal of
  every other backend.

## Context

ADR 0077 §8 lets a codec's bound name a limit, `sce:max-size="schema_max=255"`, and lets the build that GENERATES
the tree give the name another number (`sce-codegen --limit schema_max=N`). The number is resolved at the parse,
so a generated tree holds one number, and two consumers that need two numbers need two trees. A consumer that
commits its generated tree (ADR 0097) and compiles it into two crates, one per peer, would commit the tree twice,
identical but for one number in each decode, each type and each size constant. The number belongs to the crate
that compiles the tree, not to the generation: the generated tree is the protocol, the crate is the deployment.

The bound is not a number the code may merely read late. Four analyses prove facts of it at generation: the
intersection with what the length field carries (ADR 0077 §1), the totality of the encode (ADR 0065), the storage a
field is held in (ADR 0077 §7) and the codec's largest frame (ADR 0173). Each fact must hold whatever value the
crate gives, or the tree the crate compiles is unsound at that value.

## Decision

### D1. The document declares the limit, once, and the field names it

A positional codec's root may hold `<sce:build-limit name="schema_max"/>`, once per name. The `sce:max-size` of
each `tail` or `length-ref` byte string or text that writes the name (`sce:max-size="schema_max=255"`) is then
bounded by the constant the crate supplies, and the number after `=` is the default the crate takes where it
supplies none. The declaration is the document's, not the build's: a reader of the document sees which bounds are
fixed late, and the generator need not be told. Refused, each as `validation/attribute-rule-violated` on the
`<sce:build-limit>`'s `name`:

- a name that is not a limit's name (a lower-case letter, then lower-case letters, digits and `_`, the rule of
  `limits::is_name`, which the grammar's pattern repeats), so its upper case is a constant's name;
- a name declared twice;
- a name no `sce:max-size` of a byte string or a text writes;
- a name a `max-count` or a `max-depth` writes (D5);
- a name a field writes that is no `tail` or `length-ref` byte string or text;
- two fields that name it with two defaults: the crate supplies one constant, so the document writes one default;
- a default past what the field's length field carries: the default is one value the crate may give, so it is held
  to the range D3 states.

`--limit` still resolves the default (ADR 0077 §8): `sce-codegen --limit schema_max=300` moves the default the tree
writes, and the `source-hash` of every file it writes, as it moves any named bound. A crate's own value overrides
either.

A `<sce:build-limit>` of a CBOR, content-line or grammar codec is not read by that parser and is refused as an
element written where no reader looks for it (`validation/unexpected-child-element`).

### D2. The model holds the ceiling as the bound and the limit beside it

The field keeps the default as `max_size` and its name as `max_size_limit`, as §8 does, and gains
`max_size_at_build: true`; the codec keeps the names it declares, in order, as `build_limits`. Both are written in
the AST only where the document declares a limit, so every other document keeps its AST, and the review page writes
`build-limit <name>` after the codec's head.

`CodecField::bound`, the one function that answers a field's bound (ADR 0077 §1), answers `None` for such a field:
no number is the bound at generation. `CodecField::length_bound` answers the length the field may hold as every
proof reads it: `late` names the limit (`LateLimit`), and `max` is the CEILING, the largest value the crate may
give it, the most the length field carries (its largest value and `sce:length-arith`) and at most `u32::MAX`.

### D3. The crate may give a value from 1 to the ceiling, and a build that gives another is refused

A value of 0 bounds no field; a value past the ceiling is no bound of what the length field carries, and past
`u32::MAX` no bound ADR 0077 states. The generated tree asserts the range at the build that compiles it:

```rust
const _: () = assert!(
    super::limits::SCHEMA_MAX >= 1 && 4294967295 >= super::limits::SCHEMA_MAX as u64,
    "the build limit `schema_max` of the field `schema` of the codec `codec_zenoh_encoding_build_limit` is 1 to 4294967295"
);
```

so a crate that gives 0 or 4294967296 does not compile, with that sentence. The range is checked in `u64` before any
conversion, so a `usize` of a 64-bit target past `u32::MAX` is not truncated into the range.

### D4. Every analysis proves its facts at the ceiling

A fact proved at the ceiling holds at every value of the range, because each is monotone in the bound:

- **Totality (ADR 0065).** `codec_totality::byte_bound` reads the ceiling as the type's bound, so the encode is
  proved total at every value: a length the length field carries is never refused. A length that counts a body
  bounded at the build (R9) is held to no number and refused as it is for a body with no bound, the limit named.
- **The decode's refusal (ADR 0077 §2).** Each decode compares the length read with the constant, in `u64`, before
  the length is converted to `usize`: `if _len > super::limits::SCHEMA_MAX as u64`, the offset of
  `sce:length-arith` applied to the constant and not to the value, and a lower bound kept as `!(lo..=hi).contains`.
  The comparison is written even where the length field carries no more than the default, because the constant may
  be smaller. Every decode of the field reads the same constant; a length past it is `LengthOutOfRange`, before
  any byte of it is held.
- **Storage (ADR 0077 §7).** A field with no deployment capacity is held inline at the constant
  (`Bounded<_, { super::limits::SCHEMA_MAX }>`, the table's `super::limits::SCHEMA_MAX as u64`), so its storage
  follows the crate's value. A deployment's capacity is a number of the generation, checked against the ceiling as
  every capacity is checked against its bound: a capacity past the crate's value holds bytes no frame carries, which
  is waste and not a defect, so no assertion compares the two.
- **The largest frame (ADR 0173).** `codec_size` answers a new reason, `Unbounded::AtBuild`, for such a field:
  no number states the frame at generation. `largest_frame_term_at_build` states it as the build states it, the term
  of the frame (ADR 0118 D2) with each such field counted at its limit, an atom with no number at generation, by the
  one formula every frame is counted by. The Rust tree writes the term where it is a number plus each such limit a
  number of times, `MAX_ENCODED_BYTES` as `14usize.saturating_add(super::limits::SCHEMA_MAX)`, and
  its `encode_to_vec` reserves that many bytes only where the sum is below `u32::MAX`, growing past it otherwise.
  What needs a number (a broadcast log's slot, a length that counts the frame, a codec that holds this one) has
  none, and is refused by name. A codec that zero-fills to a payload's offset (`sce:dma-burst-align`) is refused at
  its first such field: its term is the larger of the padding and what precedes it, which this record does not state.

### D5. A list's count, a chain's depth and the other encodings are not fixed late

A count or a depth multiplies a frame's size, and a frame whose size multiplies a value of the crate's has no
number any analysis states at generation; a list is stored at a count no deployment capacity names. They stay §8
bounds, resolved at the parse. CBOR, content-line and grammar codecs keep §8 too: their bounds are a value type's
(ADR 0101) or an entry's, which no crate supplies. A later record may extend D1 to them with the proofs they need.

### D6. The crate supplies `limits`, beside the tree's modules

Every reference is `super::limits::<NAME>`, a `usize` constant of a module `limits` beside the modules of the
tree, the upper case of the limit's name. The tree writes, in the codec's module,

```rust
pub mod build_limits {
    pub const SCHEMA_MAX: usize = 255;
}
```

the default of each limit it declares, so a crate that keeps every default writes
`pub use super::codec_zenoh_encoding_build_limit::build_limits::*;` in its `limits`, and a crate that moves one
states it beside the glob, which a named item shadows. A tree that declares no limit names no `limits` and writes no
`build_limits`: it is the tree it was, byte for byte.

### D7. Rust implements it; every other backend refuses it by name

Rust, the reference, implements D3 to D6. C11 and C++ would read a macro the build defines before the header,
Kotlin, Go, Swift and Python a constant of the package or module that compiles the tree; no lowering of either is
written yet. Each refuses the codec at generation as `generate/unsupported-feature`, naming the
codec, the field and the limit ("codec '...': the field 'schema' is bounded by the build limit 'schema_max'
(<sce:build-limit>), which the build that compiles the tree fixes, and has no ... lowering yet"), and the refusal is
the one the conformance schedule and each backend's census read (`codec_construct_refusal`). The record view of a
link (`link_rows`) refuses such a field too. A backend that lowers it later removes its refusal in the same commit.

## Alternatives

- **A sigil in the bound itself (`sce:max-size="@schema_max=255"`), with no declaration.** It marks each use rather
  than the limit, so two fields could disagree on whether one name is late, and a reader learns which bounds are late
  only by reading every attribute. Refused: the limit is declared once, at the root, as `<sce:admission-set>`
  declares a set.
- **An environment variable or `option_env!` read by the generated code.** It is not a Rust constant expression a
  const generic may hold, it is read by the build of the tree's crate and not of the crate that uses it, and an
  unset or malformed variable is found at run time. Refused.
- **A `cfg` per value.** A cfg is a boolean: it names a set of values the tree knows in advance, which is the
  per-preset tree this record removes. Refused.
- **A trait with a default associated constant, implemented by the crate.** Const generics cannot read an associated
  constant of a generic parameter on stable Rust, so the bounded storage would lose its type. Refused.
- **A value passed at each decode.** It makes the bound a run-time argument: storage is no longer sized by the type,
  every analysis loses its number, and two decodes of one frame may disagree. Refused.
- **A tree per preset, generated with `--limit`.** It is what §8 already gives, and what the consumer asked to stop
  committing twice. Kept for the bounds of D5.
- **Proving at the default and checking the crate's value against it.** A crate that raises the value would compile
  a tree whose proofs do not hold. Refused: every proof is made at the ceiling (D4).
- **Asserting a deployment's capacity against the crate's value.** The capacity is a number of the generation, a
  value past the crate's holds bytes no frame carries, and the assertion would refuse a sound build. Refused.

## Tests

`sce-build/tests/forge_conformance.rs` compiles the tree of `tests/forge/resources/codec_zenoh_encoding_build_limit.scxml`
twice: `a_build_limit_left_to_its_default_refuses_a_schema_past_it` takes the default from `build_limits` and refuses
a schema of 256 bytes as `LengthOutOfRange` while reading one of 255 and writing it back to the same bytes;
`a_build_limit_the_crate_raises_reads_a_schema_past_the_default` states 4294967295 and reads the frame of 256 bytes
whole and writes it back to the same bytes. `a_build_limit_of_zero_or_past_its_length_field_does_not_compile` holds
D3, `a_tree_that_declares_no_build_limit_names_none` and the golden test `forge_rust_codec_zenoh_encoding` hold
that a tree without a limit is unchanged, and `a_build_limit_is_refused_by_name_on_every_other_backend` holds D7.
`sce-build/tests/a_build_limit_is_fixed_by_the_build_that_compiles_the_tree.rs` holds D1, D2 and the size of D4;
`an_encoded_length_of_a_body_bounded_at_the_build_is_held_to_no_default` (`codec_totality`) and
`a_bound_the_build_fixes_is_compared_with_its_constant_in_u64` (`generator/length_guard.rs`) hold the rest of D4;
`a_build_limit_is_a_document_the_grammar_accepts` holds the grammar to the parser, and
`a_build_limit_reads_back_and_marks_the_field_it_bounds` the review page.

## Consequences

- One committed tree serves every crate that compiles it, each with its own value, proved at all of them.
- A codec that holds a codec bounded at the build has no largest frame at generation, so a broadcast log, a length
  that counts it and a codec that embeds it are refused by name until a later record states their sizes as
  expressions of the limits (ADR 0118 D2).
- Backends other than Rust refuse such a codec until each lowers it.
