# ADR 0186 — A byte string is written as base64url or lower-case hex text by a standard algorithm of one input bound, until a generic derives its text's bound from the input's

- Status: Accepted (2026-12-03), under the owner's standing order to decide: the most long-term correct, textbook
  structure, decided rather than asked.
- Date: 2026-12-03
- Superseded by: ADR 0192 D5, built as ADR 0166 "Decided while building" records it (items 11 to 17): the standard
  generics `sce:std/text/base64url` and `sce:std/text/hex`, over the bound N of the byte string they take, replace
  `base64url_32` and `hex_32`, which are removed with their cases in the numerical conformance harness; a consumer
  moves as `docs/SCE_CODEC_CONSUMER_MIGRATION.md` says. The harness's schedule of an algorithm that builds a text
  (D3 of this record) stays, held by a fixture its own test writes.
- Extends:
  - ADR 0184 (an algorithm writes the text it returns into storage its caller holds), whose text buffer (D3) builds
    both texts and whose destination (D1) holds them to the return's bound;
  - ADR 0109 D6, which keeps an unkeyed, pure function of bytes in the standard library and not in a host feature.
- Extended by: ADR 0192 (2026-12-05), which decides the derived bound of D3: an expression of bound parameters, and
  the generics `base64url`, `hex` and `base64url_bytes` that replace the documents of 32.
- Amends: `SCE_FORGE.md` §4.12, "text-buffer-build", which gains the two standard documents as the algorithms it is
  executed by in the numerical conformance harness.
- Scope: `stdlib/text/base64url_32.scxml`, `stdlib/text/hex_32.scxml`; their cases
  (`tests/forge/conformance/fixtures.json`, `gen_cases.py`, `numerical_reference.json`); the harness's schedule
  of an algorithm that builds a text (`sce-build/src/conformance.rs`, `lang_supports_fixture`).
- Related: ADR 0050 (a bound by name, one number per build); ADR 0086 §1 (the one type grammar); ADR 0166 (a document
  may take bounds as parameters; its step 4, the elaboration of an instance, is not built).

## Context

A consumer signs the body of a webhook with `sce-host-mac`, whose tag is `bytes[32]`
(`stdlib/host/mac_result.scxml`), and sends the tag in an HTTP header, which is text. The same need comes for a
key's public half and for a signed document handed over HTTP. It asked for the base64url (RFC 4648 section 5, no
padding) and the lower-case hex text of a `bytes[N]` value, bounded by N's text length.

Read from the tree on 2026-12-03:

- **An algorithm can build such a text.** Since ADR 0184 D3 a `string[M]` local with no `init` is a text buffer
  filled by `<sce:append>` of a code point, and an algorithm reads its `bytes` parameter by `len` and an index; on
  Rust a statechart lends its `bytes[N]` variable (D2) and takes the returned text into a `string[N]` variable
  that holds at least the return's bound (D1). Only Rust builds a text in a buffer
  (`ALGORITHM_TEXT_BUFFER_BACKENDS`); every other lane refuses such an algorithm by name.
- **No bound is derived from another.** A parameter is a view of its argument and states no bound (SCE_FORGE.md
  §4.12). A return states its bound as a number or as a named limit, which has one number in a build (ADR 0050).
  ADR 0166's bound parameter is written `[$N]` and nothing else: no expression of a bound parameter is a bound,
  and no instance of a generic is generated before its step 4 (`generate/unsupported-feature`).
- The one text the standard library built before, `sce:std/merge/hlc_text`, has a fixed input and so a fixed
  text, 46 bytes.

So the text of a byte string of N bytes, whose length is `ceil(4N / 3)` in base64url without padding and `2N` in
hex, cannot be bounded by a function of N in any document today.

## What the textbooks say

- **The encodings.** RFC 4648 section 5 is base 64 over the alphabet `A-Z a-z 0-9 - _`, each group of three bytes
  four characters of six bits, most significant first; section 3.2 lets the padding `=` be left off where the length
  of the data is known otherwise, which is the form a URL, a file name and a header field carry (it is the form JOSE
  writes, RFC 7515 section 2). Section 8 is base 16; it writes the alphabet in upper case, and the digests a protocol
  prints are lower case in the common tools (Go's `encoding/hex`, Python's `bytes.hex`, coreutils' `sha256sum`).
- **The size of the text is a function of the size of the input**, and the libraries answer it in one of two ways.
  A function of a static size: C++ writes `std::array<char, 2 * N>` for an input `std::array<std::byte, N>`; Rust's
  stable const generics cannot write `2 * N` in a type (`generic_const_exprs` is unstable). Or a buffer the caller
  sizes, and an answer whether it fit: libsodium's `sodium_bin2base64(b64, b64_maxlen, bin, bin_len, variant)` beside
  `sodium_base64_ENCODED_LEN`, the `base64` crate's `encode_slice` (`EncodeSliceError`), the `hex` crate's
  `encode_to_slice` (`InvalidStringLength`). The first proves at build that every input fits; the second makes the
  same fact a failure at run time.

## Decision

### D1. Two standard algorithms of one input bound: `sce:std/text/base64url_32` and `sce:std/text/hex_32`

- Each takes `data`, a `bytes` parameter, and returns its text: `string[43]` (`ceil(4 * 32 / 3)`) and
  `string[64]` (`2 * 32`), the text of 32 bytes, the bound of the `sce-host-mac` tag and of a 256-bit key or
  digest.
- A byte string of at most 32 bytes is written whole. A longer one does not fit the return's bound, the capacity
  failure the return's type declares (ADR 0184 D1), which a statechart receives as a failed `<assign>`; no text is
  ever cut.
- The size is the input's, and the document is named by it, since the text's bound is derived from it: a caller
  holds `bytes[32]` and imports the document of 32.
- base64url is written without padding; hex in lower case, the high four bits of each byte first.

### D2. Each body is proved, and declares no failure of its own

Neither document declares `may-fail`. Every index stands under a test of that index against the length
(`i < n`, `n = len(data)`), and every character appended is proved a Unicode scalar value by the range analysis
(45 to 122, 48 to 102), so the build refuses either body the day one read or one append is no longer proved
(`algorithm/undeclared-integer-failure`), as ADR 0133 holds every body.

### D3. The general form is a generic over the input's bound, whose text's bound is derived

The textbook form is the first of the two above: the bound of the text is a function of the bound of the input,
known at build, so no input the caller can hold fails. In SCE it is one document, `sce:std/text/base64url` and
`sce:std/text/hex`, generic over a bound parameter `N` (ADR 0166), whose parameter states `bytes[$N]` and whose
return states the derived bound, `string[($N * 4 + 2) / 3]` and `string[$N * 2]`. It needs two things not built:

1. an instance generated from a generic (ADR 0166, step 4);
2. a bound written as an expression of bound parameters, and a parameter that states its bound, which ADR 0166 D2
   and ADR 0086 §1 do not admit: a record of its own amends both.

When both land, the two documents of D1 are the instances at `N = 32` and are removed, each importer writing
`<sce:bound-arg name="N" bound="32"/>` on an import of the generic, said in docs/SCE_CODEC_CONSUMER_MIGRATION.md in
that commit.

### D4. No second size is a copy

A second input bound before D3 would be the same body with another number, the duplication the repository refuses.
A consumer that needs one asks for D3's two steps, which are then the next work, not a third document.

## Considered and rejected

- **A bound the caller sizes** (`<sce:bound-param name="M"/>` on the text, `string[$M]`). It needs no bound
  expression, and it turns a fact the build knows, the length of the text of N bytes, into a failure the caller meets
  at run time when it computes M wrong. It cannot be generated before ADR 0166 step 4 either.
- **A named limit for the text** (`string[base64url_text=43]`, ADR 0050). A limit has one number in a build, so a
  build that writes a 32-byte tag and a longer document holds every such text at the longer bound, and ADR 0184 D1
  refuses a variable below it: the header's variable would be as long as the longest document.
- **The generic now.** It is refused where it would be generated, so the 32-byte tag would have no text.
- **An operator of the expression language** (`base64url(x)`). A new builtin on every lane and the Interpreter for a
  function a document states in twenty lines, and ADR 0109 D6 keeps an unkeyed pure function of bytes in documents.
- **A host feature.** A pure encoding is no effect of the host's (ADR 0109 D6).
- **Padding, and upper-case hex.** A header and a URL carry the unpadded form, and the form a reader compares with
  is the lower-case one; a reader that wants another case or padding is given it by another document, not a flag.

## Consequences

- Rust alone generates the two documents, as it alone builds a text in a buffer; each other lane refuses them by
  name, and so does the Interpreter. The numerical conformance harness schedules their cases on the lanes
  `ALGORITHM_TEXT_BUFFER_BACKENDS` lists and leaves them out of every other lane's harness by that list
  (`conformance::lang_supports_fixture`), as it does an algorithm's map by `ALGORITHM_MAP_BACKENDS`; the Interpreter
  prints its refusal. A lane that joins the list is held to both documents the day it joins.
- No decoder is written: a reader of the header compares texts, or decodes on its own side. A decoder is a later
  request, with its own refusal of a text outside the alphabet.

## Order of work

1. This record, the two documents, their cases from an independent model (RFC 4648 section 10's vectors among them)
   and their schedule in the harness. Built with this record.
2. The record that admits a bound expression of bound parameters and a parameter that states its bound (D3 item 2).
3. ADR 0166 step 4.
4. The generics of D3, replacing the two documents of D1.
