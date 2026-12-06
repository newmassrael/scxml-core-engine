# ADR 0193 — A document imports a MAC key into its host's key ring under the algorithm it names, from a field it marks secret, and SHA-1 serves only as the hash of HMAC

- Status: Accepted (2026-12-05), under the owner's standing order to decide: the most long-term correct, textbook
  structure, cost ignored, decided rather than asked. Built in the steps "Order of work" lists, each with the test
  that holds it (2026-12-05); "Decided while building" records each fork the record left open.
- Date: 2026-12-05
- Requested by: a downstream consumer, routed by the owner. A person's second factor is a time-based one-time password
  (RFC 6238 over RFC 4226), whose rules (the counter, the dynamic truncation, the window, the refusal of a step
  already used) are algorithms of the consumer's documents; the shared key and its MAC are the host's. This record
  decides the two host parts the consumer asked for: a MAC key the host keeps, made from bytes given once, and
  HMAC-SHA-1 as the algorithm of such a key. The third part, the Base32 text of the key for the provisioning address
  (RFC 4648 section 6), is a standard algorithm of the family of ADR 0186 and ADR 0192, and is not decided here.
- Extends: ADR 0109. It keeps D0's rule that a lane that does not serve an operation refuses it by name (and departs
  from its Rust-and-C++ default as ADR 0183 D1 did, D7 below), D5's random source, D6's rule that a document compares
  no secret and that a keyed digest is the host's, D7's key ring, its key-encryption key and its one use per key, and
  Open question 9's marks.
- Amends (ADR 0109 and ADR 0183 carry an "Amended by: ADR 0193" line from this record; each other document gains one
  in the landing that moves it):
  - ADR 0109 D5: the bytes a draw answers are held in a field the library marks secret (D6);
  - ADR 0109 D6: a tag is the whole tag of the algorithm of the key that makes it, HMAC-SHA-256 or HMAC-SHA-1 (D3);
  - ADR 0109 D7: the key ring holds keys a document imports, named `imported:` (D1, D5), and the input keying
    material a derivation is given is a field the library marks secret (D6);
  - ADR 0183 D8: the mark of `password` and `hash` is held at the request, which takes a value only from a place
    that marks it (D6);
  - `docs/SCE_HOST_FEATURES.md` sections 11, 12 and 13 (and sections 7 and 9, which list what each lane serves);
  - `docs/SCE_ACCEPTED_SUBSET.md` §2.12 ("Typed interface") and its appendix, for the one diagnostic code D6 adds.
- Scope: `sce-build` (the table of standard types, the library's records and enum, the boundary rule of D6 and its
  diagnostic code), `sce-rust-crypto` (HMAC-SHA-1 behind the one MAC module, the import of the key ring and the
  binding of an imported key's algorithm to its wrap), `sce-rust-host-features` (the operation, the tag of the key's
  own algorithm, the recorded starts), `sce-rust-metrics` (one operation label; the C++ header that lists the same
  labels follows). Every lane but Rust refuses the import through the table
  (`codegen/standard-host-type-not-served`).
- Related: ADR 0107 (D4, D8), ADR 0109 (D0, D5 to D8, Open questions 4 and 9), ADR 0183 (D1, D8), ADR 0186 and
  ADR 0192 (the text of a byte string, which the provisioning address needs), ADR 0187 (the standard library's
  digests).

## Context

### What a host does today

Read from the tree on 2026-12-05:

- **A MAC key is made by the host and never leaves it.** `sce-host-key-generate` with the use `mac` draws 32 bytes
  from the host's random source and keeps them in the key ring (`sce_rust_crypto::keyring::Keyring`), wrapped under a
  key-encryption key the store never holds, bound to the key's id and use (`context(id, key_use)`). The statechart
  receives the id (`generated:` and 32 hexadecimal digits) and nothing else; section 13 of
  `docs/SCE_HOST_FEATURES.md` states it: a key's material is never in a statechart.
- **A MAC is HMAC-SHA-256 and nothing else.** `sce-host-mac` answers the whole 32-byte tag
  (`sce_rust_crypto::mac::hmac_sha256`), `sce-host-mac-verify` compares through the one constant-time helper of
  the language (`same_secret`). The key store keeps an algorithm per key (`KeyRow::algorithm`), but it is a
  function of the use (`keyring::algorithm_of`: `mac` is `HMAC-SHA-256`), and the tag computed never reads it.
- **No key enters the ring from a document.** A derivation (`sce-host-key-derive`) takes `secret`, bytes the
  statechart holds, as HKDF's input keying material, and keeps the derived key: that is the one place a statechart's
  bytes become key material, and the key kept is not those bytes but a key derived from them.
- **A secret is kept in a field that marks it.** A field of an event schema may carry `sce:sensitivity="secret"`
  (ADR 0109 D14, Open question 9); a `<log>` of a value read from it writes `sce-secret`; a value carried into a
  place of no mark is no longer marked. The library marks the password and the stored hash of ADR 0183, and its
  requester hands them over as fields of records it marks. Nothing holds a request to that: a `<param>` of a marked
  request field accepts any value of the field's type, a literal included. `key_derive_request`'s `secret` is not
  marked at all, and neither is the `bytes` a random draw answers.
- **SHA-1 is in the tree twice, computed by neither SCE's code nor its hosts.** The C++ client's Windows HTTPS
  transport finds the operator's client certificate in the system store by its SHA-1 thumbprint
  (`CERT_FIND_SHA1_HASH`, `sce/src/mesh/https/WinHttpHttpsTransport.cpp`), the index the Windows certificate store
  offers; and a dependency of the Rust Mesh transport (`tungstenite`, through the `sha1` crate) computes the WebSocket
  handshake's `Sec-WebSocket-Accept` (RFC 6455 section 4.2.2), a value the protocol fixes and relies on for neither
  secrecy nor collision resistance. No host operation, standard algorithm or key uses SHA-1, and no code of SCE's own
  computes it.

### What the requester asked

- A MAC key the host holds, made from bytes given once: the secret drawn (20 bytes, RFC 4226 section 4),
  shown to the person once as the provisioning address, and imported; never kept in a session. A generation that
  answers the key's bytes once was offered as an alternative.
- HMAC-SHA-1 as a key's algorithm, so that `sce-host-mac` answers the tag of the key's own algorithm: RFC 4226 is
  HMAC-SHA-1, the key URI format's default algorithm is SHA-1, and an authenticator application that ignores the
  parameter computes SHA-1. HMAC-SHA-256 stays as it is.
- Not asked: TOTP itself as a host feature (its rules belong to the documents), and a secret sealed into the
  session's state, since a key that never leaves the host is the stronger form.

## What the textbooks say

- **A shared secret exists twice.** A one-time password key is a symmetric key both the verifier and the person's
  authenticator hold (RFC 4226 section 7.5): it is made once, given once to the authenticator over a channel the
  person trusts (the provisioning address), and from then on held by the verifier where it is used and nowhere else
  (RFC 6238 section 5.1: stored securely, decrypted only when it is needed for a verification). The shared secret
  MUST be at least 128 bits and SHOULD be 160 (RFC 4226 section 4, requirement R6), drawn from a strong random source
  (RFC 4086).
- **A key's algorithm and use are fixed when the key enters the module.** The Web Cryptography API imports raw bytes
  as a key of one algorithm, its hash included (`importKey("raw", bytes, {name: "HMAC", hash: "SHA-1"}, false,
  ["sign", "verify"])`), refuses to use it under any other, and does not export a key imported as not extractable;
  PKCS #11 fixes a key's type and mechanisms at creation, and a key marked sensitive and not extractable never leaves
  the token in the clear. NIST SP 800-57 Part 1 Rev. 5 (section 5.2) gives each key one use, and section 6.1 asks
  that a key's metadata, its algorithm among them, be bound to it with integrity, so that no one can present a key
  under an algorithm it was not made for. A key named by its algorithm per operation invites a downgrade; a key that
  carries its algorithm does not (RFC 7696, on algorithm agility: the identifier travels with the key, and a
  transition retires keys, not requests).
- **A secret is labelled at its source and the label is followed.** Denning's lattice model ("A Lattice Model of
  Secure Information Flow", CACM 1976) labels a value by the class of what it was computed from; a sink of a lower
  class takes a value of a higher one only by an explicit downgrade. A random value drawn for a key is the most
  sensitive thing a random generator gives, and a generator does not know what its output is for, so its output is
  labelled as the most sensitive use would need it (NIST SP 800-133 Rev. 2, section 3.3: the output of a random
  bit generator used for keys and other secret values is given confidentiality and integrity protection of the
  strength the key needs).
  A secret written in a program's text is no secret (CWE-798).
- **HMAC does not rest on the collision resistance of its hash.** HMAC (RFC 2104, FIPS 198-1) is a PRF when the
  hash's compression function is one (Bellare, "New Proofs for NMAC and HMAC: Security without
  Collision-Resistance", CRYPTO 2006). RFC 6194 finds that the attacks on SHA-1's collision resistance do not carry
  over to HMAC-SHA-1; NIST SP 800-107 Rev. 1 (section 5.3) states HMAC's security strength from its key and its tag
  length, not from collision resistance; NIST SP 800-131A Rev. 2 disallows SHA-1
  for generating digital signatures and finds it acceptable for applications that are not digital signatures and
  do not require collision resistance (section 9), names HMAC over SHA-1 among the MACs, and finds HMAC generation
  acceptable with a key of at least 112 bits (section 10, Table 9). SP 800-57 Part 1 Rev. 5 (Table 3) gives
  HMAC-SHA-1 a maximum security strength of 128 bits, reached with a key of at least that length.
- **SHA-1 as a hash is broken.** Collisions were found in practice (Stevens et al., "The first collision for full
  SHA-1", CRYPTO 2017) and chosen-prefix collisions after them (Leurent and Peyrin, "SHA-1 is a Shambles", USENIX
  Security 2020). Anything that relies on two inputs never sharing a SHA-1 (a signature, a content address, a
  fingerprint, a commitment) does not get it. Even its last naming use makes room for SHA-256 (RFC 9562 section 5.5:
  where SHA-1 is unavailable or deemed unsafe, a name-based UUID over SHA-256 is a version 8 UUID, never a version 5
  one). NIST announced
  in December 2022 that SHA-1 is to be retired from every use by 31 December 2030.
- **HMAC keys.** A key longer than the hash's block (64 bytes for SHA-1 and SHA-256) is hashed first and adds nothing
  (RFC 2104 section 2); a key shorter than the tag weakens the MAC to the key's length (section 3).

## Decision

### D1. `sce-host-key-import`: a document hands its host a MAC key's bytes once and receives its id

| Operation | `type` | Request | Result |
|---|---|---|---|
| Import | `sce-host-key-import` | `key_import_request`: `algorithm` enum `key_algorithm`, `material` bytes (64), secret, `label` (64) | `key_import_result`: `key_id` string (64) |

- The records are the library's (`stdlib/host/key_import_{request,result}.scxml`) and the table names them.
- **The host keeps the key and answers its id**, `imported:` and 32 hexadecimal digits (D5); the material is never
  answered again, by this operation or any other (no key of the ring is exported but a signing key's public key).
- **Refusal** (`invalid_argument`): a `material` shorter than 16 bytes, the 128 bits RFC 4226 requires (R6),
  above the 112 bits SP 800-131A Rev. 2 accepts for an HMAC key; a value past its field's bound, which the typed
  request refuses before a host sees it. The ceiling of 64 bytes is the block of both hashes (RFC 2104 section 2).
  A document that wants the strength of its algorithm's tag gives as many bytes as the tag (20 for HMAC-SHA-1,
  32 for HMAC-SHA-256).
- **Failure**: `unavailable` (the key store, the key-encryption key or the random source the id is drawn from
  could not be used). Nothing is kept by an import that is refused or fails.
- **Repeated under one identity** (docs/SCE_HOST_FEATURES.md section 1), as a restore starts it again, it answers the
  id it answered the first time and keeps nothing more: the store keeps the identity of the invocation with the key
  in one transaction, as it keeps a generation's. Two imports of the same bytes under two identities are two keys
  with two ids; nothing in the ring tells that their material is equal.
- **Retire** (`sce-host-key-retire`) takes an imported key as any key of the ring: it then verifies and no longer
  tags.

### D2. A key's algorithm is a value of the library's enum `key_algorithm`, and it fixes the key's use

`sce:std/host/key_algorithm.scxml` is a closed enum of the algorithms a key of the ring may be imported for:
`hmac_sha256` (0) and `hmac_sha1` (1), each the algorithm of a `mac` key. The request carries the algorithm and
no use: the use follows from it, so no request names a pair that disagrees. A machine imports the enum and writes a
variant or a variable of it, refused otherwise where it is written, as `key_use` is (ADR 0109, step 4 of its order
of work); the value crosses to the host as its declared name, and the Rust host refuses any other text
(`invalid_argument`), which only a request made without the generated interface can carry.

The algorithm is the key's for its life: kept with the key (D5), bound to its wrap, never named by a request that
uses the key. A record that imports keys of another kind adds their algorithms to this enum, each with its one use.

### D3. A MAC key tags and verifies under its own algorithm

- `mac_result`'s `tag` is the whole tag of the key's algorithm: 32 bytes under HMAC-SHA-256, 20 under HMAC-SHA-1.
  The field stays `bytes[32]`, a bound the longer tag fills.
- `mac_verify_result`'s `valid` is true when `tag` is the whole tag of `message` under the key's algorithm; a tag of
  another length, a tag of the other algorithm included, is an answer, `valid` false.
- No request names an algorithm at the tag: the host reads it from the key. A key generated with the use `mac`, the
  issuing key, the audit's pseudonym key and every configured MAC key are HMAC-SHA-256, as before.
- No tag is truncated. RFC 4226's dynamic truncation (section 5.3) is a step of the document's algorithm over the
  whole tag, which it reads by its length.

### D4. SHA-1 is the hash of HMAC under an imported MAC key, and nothing else

- **One spelling.** `hmac_sha1` of `key_algorithm` is the only way a document names SHA-1, and only the import takes
  that enum. No standard algorithm of `stdlib/hash/` computes SHA-1 (RFC 9562 section 5.5 and the collisions above:
  a document that needs a digest of bytes uses `sce:std/hash/sha256`, ADR 0187), and no host operation, COSE
  algorithm, derivation, naming key, credential or audit digest uses it.
- **A host never makes a SHA-1 key.** A generated key's material no party outside the host holds, so it has no
  party to interoperate with, and is the strongest the ring makes: `sce-host-key-generate` stays HMAC-SHA-256 for
  `mac`. HMAC-SHA-1 exists in the ring only because a key it shares with an authenticator was imported for it.
- **The key ring refuses any other use.** A row whose algorithm is `HMAC-SHA-1` and whose use is not `mac` serves
  nothing (`unknown_key`), and `Purpose` serves a `mac` key only for tagging and verifying.
- **The Rust host is held to it by its linter.** `sha1::Sha1` is a disallowed type of the workspace's
  `clippy.toml` (`disallowed-types`), allowed in `sce_rust_crypto::mac` alone, so `cargo clippy -D warnings`
  refuses SHA-1 anywhere else in the Rust tree.
- **Two uses a protocol or a platform fixes are outside the rule.** The Windows transport's thumbprint is the system
  certificate store's index, by which the operator names a certificate already in the store; the WebSocket handshake's
  accept value is RFC 6455's. SCE computes neither and relies on neither for collision resistance, and the linter's
  rule reads SCE's own code, not a dependency's. Moving the thumbprint to a SHA-256 index of the store is a change of
  that transport's own.

### D5. The key ring keeps an imported key as one of its own, its algorithm bound to its wrap

- **The id** is `imported:` and 16 bytes from the host's random source (ADR 0109 D5) in lowercase hexadecimal, the
  same in every process that shares the store. `is_key_ring_id` takes the prefix; no configured key has an id
  beginning `imported:`, as none begins `generated:` or `derived:`.
- **The row** holds the use `mac`, the algorithm by the store's name (`HMAC-SHA-256` or `HMAC-SHA-1`), the label,
  the moment of the import and the state, as every key's row does (`KeyRow`), and the identity of the invocation
  (D1). The material is kept as given, 16 to 64 bytes, wrapped under the key-encryption key; it is unwrapped for each
  tag into memory wiped when it is dropped (`zeroize`), as every key is, and never printed by a `Debug`.
- **The wrap is bound to the algorithm.** An imported key's wrapping context is its id, its use and its algorithm,
  so a row whose algorithm a writer of the store changed does not unwrap and serves nothing: the key cannot be
  presented under an algorithm it was not imported for (SP 800-57 Part 1 section 6.1). A generated, derived or
  reserved key's algorithm is a function of its use, which its context already binds, so its context, and every row
  a store holds today, is unchanged. The store's layout is unchanged: its rows already hold an algorithm and a
  generation's identity.

### D6. A secret reaches its host only from a place that marks it

The material of D1 is a secret the document has held: the requester draws it to show it to the person once. What
the build can promise is that it is held in a field that marks it from the moment it exists to the moment the host
takes it, so no `<log>` writes it and no lane is handed it as an unmarked value.

- **The library marks every request field that is a secret by what the operation does with it**:
  `key_import_request`'s `material`, `key_derive_request`'s `secret` (HKDF's input keying material), and
  `password_hash_request`'s `password` and `password_verify_request`'s `password` and `hash`, as before. A
  payload signed or sealed is the document's data, not a secret of the operation, and is not marked.
- **The boundary rule.** Under `datamodel="sce-static"`, the `<param>` of a request field the library marks
  `secret` is either a read of a place whose last step is a field an event schema marks `secret` (`_event.data.f`,
  `v.f`, `v.r.f` at any depth), or the empty literal, which holds nothing (a derivation from a key leaves
  `secret` empty; a verification of a person the document does not know hands an empty `hash`, ADR 0183 D5).
  Anything else, a literal of a secret included, is refused where it is written, as
  `validation/secret-request-field-unmarked`, naming the field, the expression and the repair (keep the value in a
  field of a record whose schema marks it `sce:sensitivity="secret"`). The rule is the build's, before any lowering,
  so it holds on every lane.
- **A draw answers a marked value.** `random_bytes_result`'s `bytes` is marked `secret`. A document that draws a
  key's material keeps it in a field of its own record that marks it, from the draw's completion to the import; a
  document that draws a nonce, a salt or an id assigns it to a place of no mark, which is the downgrade, written
  where the reader sees it.
- **What the host keeps of it.** Every host that serves an operation records each start it was given
  (`take_starts`, which a scenario reads) with every field the library's request marks secret written `sce-secret`:
  an import's `material`, a derivation's `secret`, a password and a stored hash, as ADR 0183 D8 writes a password.
  Each host reads one table of the library's marks (Rust's `SECRET_FIELDS`, C++'s `SECRET_FIELDS` of
  `host/StandardHost.h`), which a test holds to the library, so one scenario judges every host. The host copies the
  material into memory wiped when it is dropped before it wraps it.

The rule checks the one boundary every secret of a host operation crosses. It is not a flow analysis of the whole
document: a value carried out of a marked field into a place of no mark is still unmarked from there on, as ADR 0109
Open question 9 decided, and a flow analysis that follows a label through every assignment is a record of its own.

### D7. Rust serves the import; every other lane refuses it by name

The table's row `sce-host-key-import` is served by `KEY_IMPORT_REFERENCE_HOSTS`: Rust. Every other lane, C++ and the
Interpreter included, refuses a machine that imports a key as `codegen/standard-host-type-not-served`, naming Rust.
This departs from ADR 0109 D0's default of Rust and C++, as ADR 0183 D1 did: the one consumer verifies a second
factor on its server alone, and its C++ client holds no shared key. `sce-host-mac` and `sce-host-mac-verify` stay
served by Rust and C++: no key of the C++ host's ring is imported, so every one it holds is HMAC-SHA-256. libsodium
has no SHA-1; C++ joins the import in the change that lands its HMAC-SHA-1 and the test that holds it, when a
consumer needs it.

### D8. What a document does with it (the consumer's worked case, decided by no host)

Every rule below is the document's, written as algorithms and states; the host is asked for a draw, an import and a
tag.

1. **Enrol.** Draw 20 bytes (`sce-host-random-bytes`), assign them to a field of the document's own record that
   marks them, import them as `hmac_sha1` with a label, and on the import's completion write the provisioning
   address (`otpauth://totp/...?secret=<Base32>&algorithm=SHA1&digits=6&period=30`), hand it to the person in a
   field of the reply's record that marks it, and assign the empty value to the field that held the material, in the
   same transition. The key's id is what the session keeps. Between the draw and the import's completion the
   material is in the session's state, sealed with it at rest (ADR 0109 D8); after it, nowhere.
2. **Verify.** For a code the person gives at time `now`: the step `T = floor(now / 30 s)` (RFC 6238 section 4.2);
   for `T - 1`, `T` and `T + 1` (the window of one step either side the requester chose; section 5.2 recommends at
   most one step of delay), the tag of `T` as 8 big-endian bytes under the key (`sce-host-mac`); the dynamic
   truncation of the whole tag (RFC 4226 section 5.3: the low four bits of its last byte are the offset, the 31 bits
   from there the number) modulo `10^6`; the code matches when one of the three
   numbers equals it. A step at or before the last one accepted is refused (RFC 6238 section 5.2). The comparison is
   of two integers of one width, which no lane makes in a time that depends on where they differ; no tag is compared
   by the document (ADR 0109 D6).

## Considered and rejected

- **A generation that answers a `mac` key's material once** (the requester's alternative; PKCS #11's extractable
  key, a TOTP service that shows its key at creation). It ends section 13's promise that no key the host made ever
  leaves it, adds an attribute (extractable or not) to every key of the ring and a second meaning to the generation's
  result, and leaves a key made elsewhere (one an earlier system kept) with no way in. The import serves both a new
  key and a key that exists, and the host's own keys stay never exported.
- **A `key_use` field beside the algorithm** (the Web Cryptography API's usages). Two fields that can disagree need a
  refusal for every pair that does; the algorithm already fixes the use.
- **The algorithm named at each tag** (`mac_request.algorithm`). A request could then use a key under an algorithm it
  was not made for, the downgrade SP 800-57 and RFC 7696 warn of.
- **A value type of its own for a secret** (`secret<bytes[N]>`). Seven lanes and every operation would learn a
  type the mark already is: a label the build follows by the type of the field it is read from.
- **A random operation of its own for a secret** (`sce-host-random-secret`). It would be the draw again with a mark
  on its result; a draw labelled at its source, which the document downgrades where it means to, is the one draw.
- **A wrapped import** (a key sealed under a transport key the host holds: RFC 5649 key wrap, RFC 6030's portable
  symmetric key container, PKCS #11's unwrap). It keeps a key out of a document that never needs to see it; this key
  is shown to the person, so the document holds it anyway. A migration from a system that exports its keys wrapped
  is a record of its own when one is asked.
- **An id derived from the material.** It would make two imports of equal secrets one id, which tells whoever sees
  the ids that two persons share a key.
- **Accepting keys of 80 bits**, which some older authenticators were provisioned with. RFC 4226 requires 128; such a
  person enrols again.
- **HMAC-SHA-512** (RFC 6238 allows it). Not asked; it is one more variant of `key_algorithm` when it is.
- **An unkeyed SHA-1 in the standard library** (for a version 5 UUID or a content address of an older system). Its
  collision resistance is gone, and the one naming use left defers to SHA-256.
- **TOTP or HOTP as a host operation** (a verification that takes a code). The counter, the window and the refusal
  of a used step are the document's rules, which the requester keeps; the host gives the tag.

## Consequences

- A document can hold a shared key in its host and compute one-time passwords against it, without the key in its
  state after enrolment, and choose per key HMAC-SHA-1 for an authenticator that computes nothing else or
  HMAC-SHA-256 for one that does.
- The tag of `sce-host-mac` is 20 or 32 bytes by the key, so a document that reads it reads its length.
- A `<param>` that hands a secret field an unmarked value is refused: a document that passed a literal password, or an
  unmarked variable as a derivation's `secret` (the fixture `static_host_cose` does), keeps the value in a marked
  record instead.
- A statechart under a data model other than `sce-static` that imports the library's random draw or derivation is
  refused at the import, since each record now marks a field, as one that hashes a password is (ADR 0109 Open
  question 9).
- A `<log>` of a value read from a draw's result writes `sce-secret`.
- SHA-1 enters the Rust tree as the `sha1` crate, reachable from `sce_rust_crypto::mac` alone. NIST's retirement
  of SHA-1 at the end of 2030 is met by importing no new `hmac_sha1` key and retiring the ones the ring holds, a
  document's decision; withdrawing the variant then is a record of its own.
- The engine's own copy of a request's values is not wiped when the request ends; the host wipes what it copies.
  Wiping a marked value wherever the engine holds it belongs to the flow analysis D6 leaves to its own record.

## Order of work

Each a commit with its test.

1. This record.
2. The library and the table: `stdlib/host/key_algorithm.scxml`, `key_import_request.scxml` and
   `key_import_result.scxml`; the marks on `random_bytes_result`'s `bytes` and `key_derive_request`'s `secret`;
   the row `sce-host-key-import` served by `KEY_IMPORT_REFERENCE_HOSTS`. Tested by
   `a_key_import_is_served_on_rust_and_refused_elsewhere` and
   `a_key_algorithm_that_is_no_value_of_its_enum_is_refused_where_it_is_written`
   (`sce-build/tests/the_standard_host_features_are_one_set.rs`), and by `the_table_and_the_library_name_each_other`.
   The static trees whose fixtures import a moved record are generated again.
3. D6's boundary rule, its code `validation/secret-request-field-unmarked` (`DiagnosticCode`,
   `ALL_DIAGNOSTIC_CODES` and its count, `schemas/sce-diagnostic.v1.schema.json`, the appendix of
   `docs/SCE_ACCEPTED_SUBSET.md` and its count, the catalog of `SCE_ERROR_CONTRACT.md`), and `static_host_cose`'s
   derivation moved to a marked record. Tested by
   `sce-build/tests/a_secret_reaches_its_host_only_from_a_marked_place.rs`
   (a marked place, the empty literal, a literal, an unmarked variable, a conditional of two marked places), with a
   mutation casefile on the test that the place's last field is marked.
4. `sce_rust_crypto`: `mac::MacAlgorithm`, HMAC-SHA-1 on the `sha1` crate of the `digest` that `hmac` 0.12 and `sha2`
   0.10 implement (0.10; the lock's 0.11 is `tungstenite`'s, and the two meet when the crate moves to that `digest`),
   held to RFC 2202's seven cases and to RFC 4226 Appendix D's HOTP values, HMAC-SHA-256 to RFC 4231 as before; the
   import of the key ring (D5) with its wrap context and its refusal of a SHA-1 row of another use; `clippy.toml`'s
   disallowed type. Tested by `backends/rust/crypto/tests` (an imported key whose stored algorithm was changed serves
   nothing; a repeated import answers one id).
5. The Rust host: the operation, the tag and the verification under the key's algorithm, the recorded start
   (`take_starts` writes `sce-secret`), the metrics label (Rust, `tests/metrics/metric_names.json`, and C++
   `host/Metrics.h`, an embed input committed with its emitted manifest). Tested by
   `backends/rust/host-features/tests/keys.rs`.
6. The fixture `static_host_totp` and its scenario on Rust: a statechart imports RFC 6238 Appendix B's SHA-1 seed,
   computes the appendix's eight-digit codes at its times through `sce-host-mac` and its own truncation, accepts a
   code one step early and one late, refuses one two steps away and one of a step already used; the Interpreter's
   lowering test names the fixture among those refused as unserved.
7. `docs/SCE_HOST_FEATURES.md` sections 7, 9, 11, 12 and 13, `docs/SCE_ACCEPTED_SUBSET.md` §2.12, and the
   "Amended by: ADR 0193" lines of the documents each step moved.

## Decided while building

Steps 2 and 3, the library and the boundary rule (2026-12-05), each fork decided where the record left it open.

1. **The row `sce-host-key-import` is the last of the table**, after the generation of a key, and the test that the
   table and the library name each other walks each enum a request imports (`key_use` for a generation,
   `key_algorithm` for an import), so a request whose enum is renamed fails the test that names it.
2. **The boundary rule is asked of a host-run `<invoke>` before its request's fields are typed**, so a literal or a
   conditional handed to a secret field is refused for the secret it would carry, on the `<param>`'s row, and not for
   a type the value happens to have (`static_datamodel.rs`, `Judge::secret_request_field`).
3. **A read is marked when its last step is a field its record marks** (`sensitivity::read_field_mark`): the place
   the `<param>` writes is walked from its root, and the mark read is that of the field the last step names in the
   record the step before it reaches. A whole record is no read of a marked field, nor is a field of no mark inside a
   record a marked field holds; a value computed from marked places (a conditional, a concatenation, a length) is
   no read at all, as D6 says, since the rule follows no mark through an expression. The one literal taken is the
   empty one.
4. **`static_host_cose` keeps its derivation in a variable of the request's own record**, `record:KeyDeriveRequest`,
   assigned whole from the event that asks for it: the library's schema marks `secret`, so the fixture needs no schema
   of its own.
5. **The probes of `the_standard_host_features_are_one_set.rs` keep each secret in a schema of their own** whose
   fields carry the marks the library's request carries, read from the library's text, so a mark the library adds
   moves the probes with it and no probe hands a secret from an unmarked variable.

Step 4, the key ring and HMAC-SHA-1 (2026-12-05).

6. **`MacAlgorithm` is the one way to HMAC-SHA-1** (`sce_rust_crypto::mac`): its `HmacSha1` tags through a private
   function, the one item of the Rust tree that names `sha1::Sha1`, under an `allow` that cites D4. The lock lists
   `sha1` 0.10.7 beside `tungstenite`'s 0.11.
7. **A MAC key is handed with its algorithm** (`Keyring::mac_key`, a `MacKey` that tags and verifies): an
   imported key's algorithm is its row's, every other MAC key's is HMAC-SHA-256, and a row that names another for a
   key not imported serves nothing (`unknown_key`). `Keyring::material` serves a MAC key only when it is
   HMAC-SHA-256, the digest every caller of bare material computes, so no caller can tag an HMAC-SHA-1 key as
   HMAC-SHA-256.
8. **An imported row whose algorithm was changed fails as a row that does not unwrap** (`unavailable`), as one
   wrapped under another key-encryption key does; a row naming an algorithm `MacAlgorithm` does not know is
   `unknown_key`, as is an imported row of another use and a row of another use that names HMAC-SHA-1.
9. **The material's bounds are a type** (`ImportedMaterial::new`, 16 to 64 bytes or `None`), so the ring keeps no
   key outside them and the host answers `invalid_argument` where it builds one. An import shares the store's record
   of what an invocation made with a generation (`KeyStore::generated_by`): one identity names one key.
10. **The workspace's `clippy.toml` marks the entry `allow-invalid`**: a crate with no `sha1` among its
    dependencies cannot name the type, and clippy otherwise warns that the path reaches nothing.
    `backends/rust/runtime/clippy.toml`, which clippy reads in place of the workspace's for that crate, repeats it.

Step 5, the Rust host (2026-12-05).

11. **One table names what a start records as `sce-secret`** (`SECRET_FIELDS` of the host's `lib.rs`), in place of
    the password module's own: a derivation's `secret`, a password and a hash, and an import's `material`. A test
    reads every request of the library that marks a field and holds the table to it
    (`each_field_a_request_marks_secret_is_recorded_as_sce_secret`), so a mark the library adds without the host is
    red.
12. **The host tags through `MacKey` for every key**: a key of the ring is handed with its algorithm, and a configured
    one is `MacKey::hmac_sha256`, so no path of the host names an algorithm apart from its key.
13. **`sce-host-key-import` is the last type of every list** (the host's `TYPES`, `HostOperation`,
    `tests/metrics/metric_names.json`, `host/Metrics.h`), as it is of the build's table: the C++ registry's
    operations are positional, and no label of a type that exists moves.
14. **The request's `algorithm` is read by its variant's declared name** (`hmac_sha256`, `hmac_sha1`); the name a
    store writes (`HMAC-SHA-1`) is refused, as any other text is.

Step 6, the fixture (2026-12-05).

15. **The counter and the truncation are algorithms beside the fixture** (`algorithm_totp_counter.scxml`,
    `algorithm_hotp_truncate.scxml`), not documents of the standard library: D8 makes them the document's rules,
    and the record names no library algorithm. The truncation answers RFC 4226's 31-bit number and the statechart
    takes it modulo `10^8`, so one truncation serves the six digits of D8 and the eight of RFC 6238's appendix.
    Neither declares a failure: every shift count, byte and index is proved.
16. **A step is a `uint64`, as RFC 4226's counter is**, and the machine keeps `next_step`, the first step it still
    accepts, 0 before it accepted any, so no value stands for "none". The step of `utc_ms / 30000` is an `int64`
    stored into it, the checked narrowing of a store: a time before 1970 is `error.execution`, never a step.
17. **The window is probed T - 1, T, T + 1, one tag each, and the first equal code decides**: accepted when its step
    is at least `next_step`, used when it is not. A code that equals no step's is rejected, whether it is two steps
    away or of no step.
18. **The scenario is a Rust test** (`a_machine_accepts_the_codes_of_rfc_6238_within_one_step_and_each_step_once`
    in `backends/rust/scenarios/tests/host_features.rs`), not a scenario of `tests/host_features/scenarios`, which
    every lane replays: the import is Rust's alone (D7). The codes of the appendix's six times are its own; the
    codes of the steps beside them were computed apart from SCE, as HMAC-SHA-1 under the appendix's seed.

Step 7, the documents (2026-12-05).

19. **Section 10 of `docs/SCE_HOST_FEATURES.md` moves too**, by one sentence: no configured key's id begins
    `imported:`, as none begins `generated:` or `derived:`, which D5 states and the host's `ReservedKeyId`
    refuses. Section 7 states the boundary rule of D6 beside the other rules a build holds a request to.
20. **ADR 0109's and ADR 0183's amendment lines say the record is built**, in place of "not yet built"; the other
    documents each step moved (`docs/SCE_HOST_FEATURES.md`, `docs/SCE_ACCEPTED_SUBSET.md`) carry their own line.
    `SCE_ERROR_CONTRACT.md` keeps no amendment lines; its catalog row names this record.

The record of a start, found in verification (2026-12-06).

21. **Every host that serves an operation records each field its library request marks secret as `sce-secret`**,
    not `material` alone (D6, "What the host keeps of it"). Step 5's table made the Rust host record a
    derivation's `secret` so, while the C++ host recorded every field as given and the scenario of
    `static_host_cose` expected the raw secret, so one scenario could not judge both hosts. The C++ host now reads
    one table, `SECRET_FIELDS` of `host/StandardHost.h`, through `recordedParams`; it names every mark of the
    library, an operation C++ does not serve included, so the test that holds it to the library
    (`AStandardHostStarts`, `tests/integration/AStandardHostStartsTest.cpp`) asks for equality, as the Rust test
    does. The audit log's marker is the same constant (`AUDIT_SECRET_MARKER` is `SECRET_MARKER`), so a secret has
    one spelling in a start and in a log.
