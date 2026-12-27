# ADR 0188 — A text is normalised to NFKC and tested for stability by the pinned Unicode data

- Status: Accepted (2026-12-04), under the owner's standing order to decide: the most long-term correct, textbook
  structure, cost ignored, decided rather than asked.
- Date: 2026-12-04
- Extends: ADR 0149 (a text is tested against a regular language and normalised to NFC by the pinned Unicode data),
  whose D5, D6 and D6a this record carries from NFC to NFKC and to the test of a stabilised text. NFC itself, ADR
  0149's step 7, is built as this record's step 2, under that record's decisions and tests.
- Amends, once each step lands (each amended document gains an "Amended by: ADR 0188" line in the landing that moves
  it):
  - ADR 0149: "Not in scope" loses NFKC; D5, D6 and D6a gain `nfkc`, `is_nfkc` and `is_stabilized`;
  - `unicode/pin.toml`: the growth of a text under NFKC at the pin (`[normalization] nfkc_growth`), and the
    conformance data of the pinned version (`[conformance]`, D7);
  - SCE_FORGE.md §3.4 and docs/SCE_ACCEPTED_SUBSET.md §3.4.1: the vocabulary gains `nfc`, `is_nfc`, `nfkc`,
    `is_nfkc` and `is_stabilized`;
  - the comment of `stdlib/text/utf8_length.scxml` that says normalisation is not provided, as ADR 0149 D5 amends it.
- Scope:
  - `backends/rust/regexp` (`sce-rust-regexp`): the normaliser module (D4) and its tests;
  - `backends/rust/portable-bytes`: a text a writer writes within a bound the build proved (D4);
  - `sce-build/src/forge`: the vocabulary, the types, the bound of a normal form (D6), the Rust lowering and the
    refusals of every other lane (D5);
  - `sce-build/tests/fixtures/normal_forms` and the Rust tree `rust-static-datamodel`: the machines of D8;
  - `unicode/`: the growth and the conformance data (D1, D7).
- Related: ADR 0050 (a bound read by name), ADR 0086 section 8.6 (c) (the bound of an expression's text), ADR 0133
  (a check the build proves is not generated), ADR 0158 D6 (the Unicode pin), ADR 0176 (the record of upstream
  sources a build compiles), ADR 0183 (a password is kept as the hash its host makes), ADR 0184 (a text an
  algorithm returns is written into storage its caller holds).

## Context

A document that keeps a person's password hands it to the password hash of ADR 0183. The requester of that host
feature asked for the text to be normalised before it is hashed, as NIST SP 800-63B advises: where a verifier
accepts Unicode in a password it should apply the normalisation process for stabilised strings, with NFKC or NFKD
(UAX #15; SP 800-63B Rev. 3 section 5.1.1.2, Rev. 4 section 3.1.1.2). The rule (normalise, and when) is the
document's; ADR 0183 D9 keeps it out of the host, which hashes the bytes it is given. What the tree held on
2026-12-04:

- **ADR 0149 decides NFC and leaves NFKC out.** D5 decides `nfc(t)` and `is_nfc(t)`: `nfc` of a `string[B]` is a
  `string[3B]`, total, through ICU4X's composing normaliser at the pin; D6 serves both on Rust and refuses them by
  name elsewhere; D6a reads them in the model as uninterpreted functions with laws. Its "Not in scope" names "NFD,
  NFKC and NFKD".
- **NFC is not built.** ADR 0149's steps 4 and 5 (the I-Regexp crate and build-time regular expressions) landed;
  step 7 did not. No crate of the workspace requires `icu_normalizer`; `Cargo.lock` holds 2.2.0 only through
  `url`'s IDNA in a test crate.
- **The crate that links the pinned data is `sce-rust-regexp`.** It requires `icu_properties` at the pin and holds
  `UNICODE_VERSION`, which every unit that reads Unicode data asserts when it is compiled (ADR 0149 D4).
- **A `string` is well-formed UTF-8 on every lane** (ADR 0149 D8), so a normaliser never tests well-formedness.
- **A store of a text into a smaller place is checked.** The build proves a store fits from the bound of the text
  the expression denotes (ADR 0086 section 8.6 (c), `forge::text_bound`); one it cannot prove is a checked store
  that fails past the place's bound (ADR 0133).
- **The password request's field is a `string[1024]`** (`sce:std/host/password_hash_request`), marked secret. The
  requester's rule is to normalise first and refuse a text past 1024 bytes after it (ADR 0183, "What the requester
  fixed").
- **The refusal of a text facility on a lane that does not serve it was `expression/unsupported-construct`**, of exit
  status 4, when this record was written; it is `codegen/text-facility-not-served`, of exit status 7. A
  tree of every lane generates every fixture of `sce-build/tests/fixtures/static_datamodel`, and only a refusal of
  exit status 7 declines a member there.

## The textbook structure

- **NFKC is compatibility decomposition followed by canonical composition** (UAX #15, section 1). NFKD maps each
  code point by its full compatibility decomposition and puts the combining marks in canonical order; NFKC then
  composes each pair the canonical composition table holds and no exclusion removes. Its conformance is
  `NormalizationTest.txt` of the same version: for every line, c4 = NFKC(c1) = NFKC(c2) = NFKC(c3) = NFKC(c4) =
  NFKC(c5), and every assigned code point part 1 does not list is its own normal form.
- **A normal form grows a text by a bounded factor, and only NFC's is a guarantee.** UAX #15 section 9 tables the
  most a code point grows under each form: in UTF-8, three times under NFC and NFD, eleven under NFKC and NFKD
  (U+FDFA, three bytes, whose compatibility decomposition is eighteen code points and 33 bytes). The Stability
  Policy keeps NFC's bound for every later version (ADR 0149 D5). It fixes no compatibility mapping of a code point
  not yet assigned, so a later version may assign one whose decomposition is longer: the NFKC factor is a fact of
  one version's data.
- **A text's growth is bounded by its code points' growth.** NFKC(t) is the canonical composition of NFKD(t), and
  NFKD(t) is the decompositions of t's code points put in canonical order, so |NFKD(t)| is the sum of their
  |NFKD(c)|. Canonical composition replaces a pair of code points by one whose UTF-8 is never longer than theirs
  (a primary composite is decomposed by its canonical mapping into the pair it composes from). So |NFKC(t)| is at
  most F times |t| in UTF-8, F the largest |NFKD(c)| / |c| over the code points of the data.
- **A stabilised text is one no later version normalises otherwise** (UAX #15, "Stabilized Strings"). A normal form
  of assigned code points is stable by the Stability Policy; a code point not yet assigned has no decomposition today
  and may have one later. So a text is stabilised exactly when none of its code points is unassigned. A
  noncharacter is not unassigned in that sense: its General_Category is `Cn`, but it is designated, permanently, and
  never gains a decomposition (the Unicode Standard, section 23.7).
- **A verifier normalises with a stabilised process** (NIST SP 800-63B): a hash stored under one Unicode version
  must still verify under the next. A password holding a code point assigned later with a compatibility mapping
  would normalise differently after the pin moved, and its owner could no longer sign in.

## Decision

### D1. `nfkc(t)` and `is_nfkc(t)`

- **`nfkc(t)`**, for `t` a `string[B]`, is the NFKC of `t` (UAX #15), a `string[F*B]`, total. `F` is the growth
  of NFKC at the pin: the largest |NFKD(c)| / |c| in UTF-8, rounded up, over every scalar value of the pinned data,
  11 at Unicode 17.0.0. It is a named constant of the pin, `nfkc_growth` in `unicode/pin.toml`, and of the runtime,
  `sce_rust_regexp::NFKC_GROWTH`, which the build reads. A test computes it from the data and holds both to it: a
  pin that raises it fails that test, and the change of every `nfkc` result's bound is then a deliberate one.
- **`is_nfkc(t)`** is whether `t` is in NFKC, total, a `bool`.
- Both read the pinned Unicode version (ADR 0158 D6) through `icu_normalizer`'s composing normaliser, required
  exactly at the pin as `icu_properties` is.

### D2. `is_stabilized(t)`

- **`is_stabilized(t)`** is whether no code point of `t` is unassigned in the pinned data: of General_Category
  `Cn` and no noncharacter. Total, a `bool`.
- **Normalising and refusing stay apart.** `nfkc` normalises every text; whether an unstabilised one is refused,
  and with what answer, is the document's rule. A function that refused one would merge that rule into the
  operation, and `nfkc` would no longer be total.

### D3. The laws the model reads

ADR 0149 D6a reads each operation as a function it does not interpret. The three of this record are constrained by
what holds of every input: each is total over a `string` and deterministic for one pin; `nfkc(nfkc(t)) = nfkc(t)`;
`is_nfkc(t)` holds exactly when `nfkc(t) = t`; `nfc(nfkc(t)) = nfkc(t)` and `nfkc(nfc(t)) = nfkc(t)` (UAX
#15); `nfkc(t)` is at most `F` times as long as `t` in UTF-8 (D1); `is_stabilized(t)` implies `is_stabilized(nfkc(t))`, since the
decomposition of an assigned code point is assigned code points.

### D4. One normaliser module, written into the destination's storage

- **`sce-rust-regexp` holds the module** (`normal`): `nfc`, `is_nfc`, `nfkc`, `is_nfkc` and `is_stabilized`, with
  the growth constants `NFC_GROWTH` (3) and `NFKC_GROWTH` (D1). It is the crate that already links and asserts the
  pin, so a unit has one `UNICODE_VERSION` assertion whatever Unicode operations it makes, and a machine that calls
  none links no normalisation data (ADR 0149, Consequences).
- **A normal form is written through a `core::fmt::Write` sink** the caller holds; the module allocates no text.
  A Rust machine holds the result in a `SceString` of the bound the build computed (D6), written by
  `SceString::written`, which `sce-portable-bytes` gains beside `within`: the text a writer writes, under a bound
  the build proved, so a write past it breaks that proof and stops the program as `within` does (ADR 0133).
  `SceString` gains `core::fmt::Write`, which refuses a write past its bound.
- **What allocates.** ICU4X's normaliser keeps the combining marks that follow one starter in a buffer of seventeen
  inline, which spills to the heap only for a longer run. A text whose starter is followed by more than seventeen
  combining marks is the one input that allocates while it is normalised. Every Rust target the lane builds for has
  an allocator (`icu_properties` links `alloc` already), and the result itself never allocates.
- **The unit names the pin.** A unit that calls one of the five declares `UNICODE_VERSION` and asserts at compile
  time that it is the runtime's, by the items an automaton's block already prints (ADR 0149 D4).

### D5. Lanes

- **Rust, native and wasm32**: the five operations.
- **Every other lane and the Interpreter** refuse a call of any of them by name before their emitter is reached, as
  for `matches` and `search` (ADR 0149, "Decided while building step 5", item 9): `codegen/text-facility-not-served`
  naming the operation, the lane and the lanes that serve it, of exit status 7. In a statechart the same is said
  within `generate/unsupported-feature`, of the same status, as of every expression a lane does not lower.
- **Where a machine that normalises is generated.** Its refusal on the other lanes was of exit status 4, which no
  tree declines, when this record was written, so such a fixture is not one of
  `sce-build/tests/fixtures/static_datamodel`, which every lane's tree generates. It is one of
  `sce-build/tests/fixtures/normal_forms`, generated into the Rust tree by a generation of its own, as the fixtures
  of `in_place` are (ADR 0175), and driven by tests of the Rust lane. A refusal of exit status 7 lets such a fixture
  stand among the ones every lane's tree generates.
- **A lane joins** by linking its own normaliser at the same pin and passing the tests of D7 with it.

### D6. The bound of a normal form

- The analysis of the bound of an expression's text (ADR 0086 section 8.6 (c)) gains one rule: `nfc(t)` is bounded
  by three times `t`'s bound and `nfkc(t)` by `F` times it. So a store of `nfkc(t)`, `t` a `string[256]`, into a
  `string[2816]` is proven to fit and checks nothing, and a store into a `string[1024]` is a checked store that
  fails past it (ADR 0133).
- On Rust, the normal form of an operand with no bound the build knows is refused by name
  (`expression/unsupported-construct`), naming the operand and why it has none: the result's storage is the bound.

### D7. The conformance data is part of the pin

- `unicode/NormalizationTest.txt` is the Unicode Consortium's file of the pinned version, committed beside the pin.
  Every column, part line and the header with its terms of use are as published; each data line's trailing comment
  is removed. That comment renders the line's columns in their own characters and names their code points: it
  repeats what the columns state, and no test reads it.
- `unicode/pin.toml` names the published file's SHA-256 and the committed file's (`[conformance]`), and
  `the_unicode_pin_names_the_data_the_lock_holds` holds the committed file to its hash and its header to the pinned
  version. A move of the pin moves the file, its hashes, the requirements and the lock in one change, judged by
  every test that reads them.
- The tests of the module read it: the conformance of NFC and NFKC on every line and on every code point part 1
  does not list, the agreement of `is_nfc` and `is_nfkc`, and the growth of every line under the bound of D1.
- **Not the record of upstream sources** (`third_party/dependencies.json`, ADR 0176): that record names the sources
  a build compiles, read by CMake and Bazel into a store. This file is compiled into no build: it is data a test of
  the pin reads, and it moves only with the pin.

### D8. What a document that keeps a password writes

The requester's document normalises a password before it is hashed, by the operations above and its own rules:

- the event that hands it a password carries a `string[256]` marked secret (at least 64 characters of four bytes,
  as SP 800-63B asks a verifier to accept);
- a password that is not stabilised is refused when it is set, and an attempt that is not answers "invalid" without
  being hashed (`!is_stabilized(...)`);
- otherwise the document stores `nfkc(...)` in a field of a record whose schema marks it secret, of
  `string[2816]` (256 times 11), which the build proves it fits (D6);
- a normal form past the request's 1024 bytes is refused by the document's own test (`len(...) > 1024`), and the
  rest is handed to the request's field, whose bound stays the library's.

The fixture `sce-build/tests/fixtures/normal_forms/password_nfkc.scxml` is that document, and
`a_password_typed_in_another_form_verifies_against_the_hash_of_its_normal_form` drives it against the reference
host.

### Not in scope

- NFD and NFKD (the stored form of a password is the composed one), case folding (SP 800-63B keeps passwords
  case-sensitive), NFKC_Casefold, the Stream-Safe Text Format, and RFC 8265's OpaqueString profile (it maps with
  NFC, and the requester asked for SP 800-63B's rule).
- The five operations on any other lane.

## Consequences

- A document writes the rule a verifier normalises by, and the host hashes the bytes the document handed it.
- `nfc`, `is_nfc`, `nfkc`, `is_nfkc` and `is_stabilized` become vocabulary names, so a document that declares a
  callable of one of those names is refused where it declares it (`crate::forge::namespace`).
- The bound of an NFKC result is the pin's, not a guarantee: a pin that raises `nfkc_growth` changes the type of
  every `nfkc` result, and the test of D1 makes that change visible where the pin moves.
- A machine that normalises carries ICU4X's normalisation data on the Rust lane; one that does not carries none.
- The repository holds the conformance file of the pinned Unicode version, about 1.1 MB.

## Alternatives rejected

- **NFKC as a standard library document.** Its tables are the pinned Unicode Character Database, tens of kilobytes
  per version, and ADR 0149 D5 keeps normalisation a vocabulary operation over pinned data, not a document.
- **Normalising inside the password host.** It puts a rule in host code, and the host would hash bytes the document
  never saw (ADR 0183 D9).
- **An `nfkc` that refuses an unstabilised text.** It merges a rule into a function (D2).
- **A bound of `string[18B]`, from the most code points a code point decomposes to.** It counts UTF-16 or UTF-32
  units; a `string` is bounded in UTF-8 bytes, where the factor is 11.
- **A growth written into the build as a literal.** The build reads `NFKC_GROWTH` from the crate that normalises,
  which a test holds to the data and to the pin: one number, three places that agree by test.
- **The conformance file fetched from the store of ADR 0176 when a test runs.** A test of the pin would depend on the
  network or on a store the Rust lanes do not populate, and the file would move apart from the pin it is data of.

## Order of work

Each step lands with a test that fails without it.

1. This record, accepted.
2. **The normaliser module with NFC (ADR 0149 step 7)**: `icu_normalizer` required at the pin, the module, the
   conformance file and its hash. Tests: `the_nfc_conformance_data_of_the_pinned_unicode_passes` and
   `nfc_grows_a_text_at_most_three_times`.
3. **NFKC and stabilised texts (D1, D2)**. Tests: `the_nfkc_conformance_data_of_the_pinned_unicode_passes`,
   `nfkc_grows_a_text_at_most_its_pinned_factor`, `a_text_with_a_reserved_code_point_is_not_stabilized`.
4. **The build (D4, D5, D6)**: the vocabulary, the types, the bound, the Rust lowering through `SceString::written`,
   the unit's `UNICODE_VERSION`, and the refusals on every other lane. Tests: the build's own in
   `a_text_is_normalised_by_the_pinned_unicode_data`, and the pin's growth held to the runtime's in it.
5. **The machines of the Rust lane (D5, D8)**: `normal_forms/text_nfkc.scxml` and `normal_forms/password_nfkc.scxml`,
   their generation in `rust-static-datamodel`, and the tests that drive them.
6. The documents named in "Amends".
