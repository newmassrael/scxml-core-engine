# ADR 0183 — A password a person chooses is kept by its document as an Argon2id hash its host makes and verifies, within a bound and outside the host's lock

- Status: Proposed (2026-12-03) under the owner's standing rule (the most long-term correct structure, textbook in its
  foundations, cost ignored; decided rather than asked). The requester fixed the scope the same day (section "What the
  requester fixed"). Nothing of it is built; "Order of work" lists the steps, each with the test that holds it.
- Date: 2026-12-03
- Amended by: ADR 0193 (2026-12-05, accepted, not yet built): D8's mark is held at the request: `password` and `hash`
  take a value only from a place an event schema marks secret, or the empty literal (an unknown person's `hash`, D5);
  any other value is refused where it is written (`validation/secret-request-field-unmarked`).
- Requested by: a downstream consumer, routed by the owner on 2026-12-03. The person aggregate of its server holds a
  password (set, changed, reset, checked at login), and its parity list waits on a password hashing host feature: a
  seam is thin (ADR 0156; ADR 0170 D5), so who may set a password, when an account locks and when a hash is made
  again stay in the document, and only the hash and its verification are the host's.
- Extends: ADR 0109. It decides what ADR 0109 left open: its textbook structure says a slow password hash (Argon2) is
  for values people choose, and its "Alternatives rejected" refuse bearer tokens under Argon2 for that reason, but no
  decision of it covers a value a person chooses. It keeps D0's rule that every other lane refuses by name (and
  departs from its Rust-and-C++ default, D1 below), D5's random source, D6's rule that a document compares no secret,
  D14's marks and D16's metrics.
- Amends, once accepted (each amended document gains an "Amended by: ADR 0183" line in the landing that moves it):
  `docs/SCE_HOST_FEATURES.md` (a new section 17; sections 7 and 9 name it).
- Scope: `sce-build` (the table of standard types and the library's records), `sce-rust-crypto` (Argon2id and the PHC
  string), `sce-rust-host-features` (the two operations, the bound, the start split around the lock),
  `sce-rust-metrics` (two operation labels; the C++ header that lists the same labels follows). Every other lane
  refuses the two operations through the table (`codegen/standard-host-type-not-served`).
- Related: ADR 0107 (D4, D8), ADR 0109 (D0, D2, D3, D5, D6, D8, D14, D16), ADR 0156, ADR 0170 (D5).

## Context

### What a host does today

- **The standard host features are one closed table** (`sce-build/src/forge/standard_host.rs`, `TYPES`), each type
  with its library records under `stdlib/host/` and the lanes that serve it. Sections 10 to 15 of
  `docs/SCE_HOST_FEATURES.md` are served by Rust and C++, section 16 by Rust; every other lane refuses a machine that
  runs one, by name.
- **The pieces a password needs exist apart.** A random source (section 11), the one constant-time comparison of a
  language (section 12: Rust's `sce_rust_crypto::equal::same_secret` on `subtle`), marks that keep a secret out of a
  log line and an audit entry (section 15; ADR 0109 Open question 9). Argon2id is in the tree only inside
  `sce-rust-trust`'s backup, where it makes a key of a passphrase (RustCrypto's `argon2` 0.6, 64 MiB, 3 passes,
  1 lane); nothing makes or reads a stored verifier.
- **The Rust reference host answers under one lock every session shares.** `serve` registers the host as the
  invoker of every standard type, and each start is answered inside the engine's invoker callback by
  `host.lock().start_for(...)` on a `Shared<T> = Arc<Mutex<ReferenceHost<T>>>` that every session of the program
  holds (`backends/rust/host-features/src/serve.rs`). Every operation of today answers in microseconds there. A hash
  of 64 MiB and 3 passes asks tens to hundreds of milliseconds of one core and 64 MiB of memory: under that lock,
  every other session's host operations would wait behind each login, and a burst of logins would take as much
  memory as there are logins.
- **No late completion reaches a pooled session.** `Outcome::Hold` exists, but a keyed pool's sessions receive only
  Mesh raises and invoke ends from their endpoint; a host completion that arrives later has no path to them. A hash
  is therefore answered within its start, on the session's own thread.

### What the requester fixed

- Argon2id at 64 MiB, 3 passes and 1 lane, in the PHC string format.
- No import of bcrypt hashes (imported persons reset their password) and no pepper.
- The server alone hashes and verifies; its C++ client does neither. So Rust alone serves the operations.
- The password field is bounded at 1024 bytes. The requester normalises the text (NFKC) before hashing, in a request
  of its own, and refuses a text past 1024 bytes after it; normalisation is the document's rule, not the host's.
- The password keeps its secret mark through the request: the document hands the request a field of a marked record,
  whose bound the build reads from its type (landed: a typed request's text is held to its field by the bound of its
  type).

## The textbook structure

**A value a person chooses is kept as a slow, salted, memory-hard hash.** A person's password is guessed from a
dictionary, so a fast digest of it is guessed at the speed of the digest; a memory-hard function makes each guess cost
memory as well as time (RFC 9106, Argon2; OWASP Password Storage Cheat Sheet: Argon2id first). Each hash has its own
random salt, so equal passwords have unequal hashes and no table of guesses serves two of them (RFC 9106 section 3.1:
16 bytes recommended).

**The cost travels with the hash.** The PHC string format writes the algorithm, its version and its parameters beside
the salt and the tag, so a verifier computes a stored hash at the cost it was made at, and a host whose cost has risen
since tells the caller to hash again at the next login (OWASP, "upgrading the work factor").

**A verification computes again and compares in constant time where the secret is held.** As for a keyed digest (ADR
0109, D6): the comparison is the host's, in time that does not depend on where two tags differ.

**An unknown user costs what a known one does.** An answer that is faster for a name with no verifier tells an attacker
which names exist (OWASP Authentication Cheat Sheet, authentication responses); a verifier with nothing to compare
does the work all the same.

**A bulkhead bounds what a burst costs.** A resource whose every use is expensive is guarded by a count of uses in
progress, and a use past it is refused at once rather than queued (Nygard, "Release It!", bulkheads and fail fast;
ADR 0109's shedding rule): a queue of hashes is the memory the bound exists to cap.

**Long work does not hold a lock shared by unrelated work.** A lock guards the shared state for the moment that state
is read or changed; work that needs only values taken from it runs after it is released.

## Decision

### D1. Two host operations, served by Rust; every other lane refuses them by name

| Operation | `type` | Request | Result |
|---|---|---|---|
| Hash | `sce-host-password-hash` | `password` string[1024], secret | `hash` string[128], secret |
| Verify | `sce-host-password-verify` | `password` string[1024], `hash` string[128], both secret | `valid` bool, `rehash` bool |

The records are the library's (`stdlib/host/password_{hash,verify}_{request,result}.scxml`) and the table names
them (`PASSWORD_REFERENCE_HOSTS`: Rust). Every other lane, C++ and the Interpreter included, refuses a machine that
runs either as `codegen/standard-host-type-not-served`, naming Rust. This departs from ADR 0109 D0's default of Rust
and C++ for a new facility, because the one consumer hashes and verifies on its server alone and a client lane that
hashed would hold a verifier it has no reason to hold; C++ (libsodium's `crypto_pwhash`, Argon2id at one lane) joins
in the change that lands its host and the test that holds it, when a consumer needs it.

### D2. The verifier is the document's state; the host keeps nothing

Login is a transition of the person's statechart, and the person's state is one aggregate. So the document keeps the
PHC string the hash answered, in a field its own schema marks secret, sealed at rest with its checkpoint (ADR 0109,
D8), and hands it to the verification. The host keeps no store of passwords, no row per name and no layout: nothing
reads a password but the statechart that owns it.

### D3. Argon2id, version 19, at a cost the host holds, written as a PHC string

- **The encoding.** `$argon2id$v=19$m=<memory KiB>,t=<passes>,p=<lanes>$<salt>$<tag>`, the salt 16 bytes and the tag
  32, each in standard base64 without padding (the PHC string format; RFC 9106 for Argon2id, with no secret and no
  associated data). At the standard cost it is 97 bytes; the result's field holds 128.
- **The salt** is drawn from the host's random source (section 11, ADR 0109 D5), so a test fixes it. A hash is not
  idempotent: an invocation a restore starts again draws another salt, which no one can tell.
- **The cost is the host's**, never the document's and never a request field (a cost a client chooses is a denial of
  service and a downgrade): 64 MiB, 3 passes, 1 lane (RFC 9106 section 4's second recommended option at one lane)
  unless the program gives another, with a **ceiling** (256 MiB, 16 passes, 16 lanes unless given another) past which
  a stored hash is not computed (D5). The program gives both with the bound of D6 as one `PasswordPolicy`
  (`ReferenceHost::set_password_policy`), whose constructor refuses a cost Argon2id does not compute or the ceiling
  does not hold, since such a host could verify no hash it made.
- **One helper.** `sce_rust_crypto::password` holds the cost, the derivation, the PHC writer and its strict reader,
  and the verification; the host calls it and nothing else of `argon2`.

### D4. A verification answers match, no match, or match to be made again

The host reads the stored string (D5), computes the tag again with its salt and cost, and compares it with the stored
tag through `same_secret`:

| Verdict | `valid` | `rehash` |
|---|---|---|
| match | true | false |
| match, to be made again: the hash's cost, its lanes, or the length of its salt or its tag differ from what the host makes today | true | true |
| no match, or a hash the host cannot use (D5) | false | false |

What the document does with `rehash` (hash again on this login, or not) is its decision.

### D5. A hash the host cannot use costs what a verification does, and is no match

The reader is strict: a string longer than 128 bytes; not `$argon2id$v=19$`; parameters other than `m`, `t` and
`p` in that order, each decimal digits without a leading zero; a salt or a tag that is not the one unpadded base64
spelling of its bytes; a salt outside 8 to 64 bytes or a tag outside 16 to 64; a cost Argon2id does not compute. Such
a string, the empty one (the hash of a person the document does not know) and a well-formed one past the ceiling are
answered `valid` false after the host computes Argon2id of the password at its own cost under a fixed salt and
compares the result through `same_secret`. It is never a failure and never a refusal: either would tell the document,
and whoever watches its answers, which stored hashes are real.

### D6. A bound on hashes in flight, answered `busy`

The host counts the hashes and verifications in progress and computes at most the policy's bound at once (4 unless
the program gives another: 256 MiB at the standard cost). A start past it fails `busy` at once: nothing is drawn or
computed, and the failure is counted under the existing label of the metrics port (ADR 0109, D16). The bound is a
count, so the memory it caps is the count times the memory of the cost in use, more for a stored hash of a higher
cost up to the ceiling, and a deployment sizes it to its memory. How often a name may try is the edge's
rate (ADR 0109, D2) and the document's rule (a lockout is a state of the statechart).

### D7. The hash runs outside the host's shared lock

A start is split at the lock. `ReferenceHost::begin_for` does under the lock what reads or changes the host's state:
it records the start, judges the request, applies an injected failure, takes a permit of D6 and, for a hash, draws the
salt. It answers every other operation there as before (`Begun::Answered`), and a password's start as a
`password::Work` (`Begun::Started`) that owns what it computes with: the password, in memory wiped when it is
dropped, the salt or the stored hash, the policy of the start, the permit and the metrics port. `serve` takes the
lock in one statement, `host.lock().begin_for(...)`, whose guard is dropped at its end, and then calls
`Begun::finish`, which computes and reports the hash and answers the start on the session's own thread, in the same
start: no late completion is needed (Context). The permit comes back when the work ends, finished or dropped.
`ReferenceHost::start_for` stays, as begin and finish in one call, for an embedding that holds no lock.

### D8. What a host records of a password

The library's records mark `password` and `hash` `sce:sensitivity="secret"`, so a `<log>` of either writes
`sce-secret` (ADR 0109, Open question 9), and a document that hands the request a field of a record it holds or
received keeps the mark to the host. The host records each start it was given (`take_starts`, which a scenario
reads) with `password` and `hash` written `sce-secret`, so it keeps neither past the start.

### D9. Ends

Failure codes: `busy` (D6) and `unavailable` (the random source gave no salt, or the hash's memory could not be had).
Refusal `invalid_argument`: a `password` past 1024 bytes or a `hash` past 128, which a typed request cannot carry.
No minimum length, composition, blocklist or lockout is the host's (NIST SP 800-63B's rules are the document's), and
the host hashes the bytes it is given: normalising them is the document's (the requester's later request).

## Not in scope

- **Hashes of another algorithm.** No bcrypt, scrypt or PBKDF2 is read: the requester imports none, and a string of
  another algorithm is no match (D5). A migration from one is a record of its own.
- **A pepper** (a key the host holds, a keyed digest of the password before Argon2id). The checkpoint that holds the
  hash is sealed at rest under the key ring (ADR 0109, D8), which gives most of what a pepper gives, and a pepper makes
  the rotation of its key a forced reset of every password.
- **Normalisation of the text** (NFKC), which the requester asks for apart: SCE has NFC only (ADR 0149).
- **A worker pool with a late completion.** Running hashes on threads of their own needs a completion path into a
  pooled session that does not exist; the shared resource is the lock and the memory, which D6 and D7 bound, not the
  session's thread. A record of its own, on measured need.
- **The trust crate's derivation.** `sce-rust-trust`'s backup derives a key from a passphrase with its own call of
  `argon2`, in a crate that does not depend on `sce-rust-crypto`. Its parameters are the standard cost's and its
  output is a key, not a stored verifier; moving it onto `sce_rust_crypto::password::derive` is a step of its own once
  that dependency is decided, held by its sealed-copy vector.

## Consequences

- A document keeps a person's password as a value only its host can check, compares no secret, and decides every rule
  around it; the host holds a cost and a bound and keeps nothing.
- A login holds up no other session's host operations, and a burst of logins costs at most the bound's memory; past
  it, a login is answered `busy` at once and the document decides whether to try again.
- A server raises its cost by giving a new policy; each person's hash is made again at their next login.
- Kotlin, Go, Python, Swift, C11, C++ and the Interpreter refuse a machine that hashes or verifies, by name.

## Alternatives rejected

- **A password store kept by the host, keyed by name.** It splits the person's state from its aggregate, needs a
  durable store and a layout for no reader but the one statechart, and makes the host the keeper of which names exist.
- **Comparing in the document.** ADR 0109 D6 and Open question 4: generated code in seven languages cannot promise a
  constant-time comparison.
- **The cost in the request.** A client-chosen cost is a denial of service upward and a downgrade downward.
- **A failure for a hash of another algorithm** (`unsupported_hash`). It tells a stored hash that is real apart from
  one that is not; no match is the answer for every hash the host cannot use.
- **Queueing past the bound.** A queue of hashes is the memory the bound caps, and holds the session's thread while it
  waits.
- **A finer lock around the hash.** Any lock taken for the whole hash serialises every password operation of the host
  behind each one; the hash needs no state of the host once its salt is drawn.
- **A hash of the host's own in place of a fixed salt for D5.** A fixed salt does the same work at the same cost, and
  keeps no state.

## Order of work

1. This record.
2. The table's two rows served by Rust (`PASSWORD_REFERENCE_HOSTS`), the four library records, and
   `docs/SCE_HOST_FEATURES.md` section 17 with sections 7 and 9. Tested by
   `passwords_are_served_on_rust_and_refused_elsewhere` and
   `a_password_past_its_fields_bound_is_refused_where_it_is_written`
   (`sce-build/tests/the_standard_host_features_are_one_set.rs`), and by `the_table_and_the_library_name_each_other`.
3. `sce_rust_crypto::password` (D3 to D5), held to phc-winner-argon2's known answers at 64 MiB and one lane
   (`backends/rust/crypto/tests/password.rs`); the reference host's `password` module, `PasswordPolicy`, the bound
   (D6), `Begun` and `serve`'s split (D7), the recorded starts (D8), and the two metrics labels (Rust,
   `tests/metrics/metric_names.json`, and C++ `host/Metrics.h`, an embed input emitted with its manifest). Tested by
   `backends/rust/host-features/tests/password.rs`.
4. The fixture `static_host_password` and
   `a_machine_hashes_a_password_and_later_verifies_an_attempt_against_it`
   (`backends/rust/scenarios/tests/host_features.rs`): a statechart hashes a password, keeps its hash, verifies a
   right and a wrong attempt, an attempt for a person it does not know, an attempt after the host's cost moved, and an
   attempt past the bound; the Interpreter's lowering test names the fixture among those refused as unserved.
