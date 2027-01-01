# The sealed record of a server's store (`SCE-SEALED-1`)

Status: `pre-release` (registered in `SCE_WIRE_CONTRACTS.md`). Decided by ADR 0109, D8
(`docs/adr/0109-a-server-on-the-public-network-keeps-what-it-owes-bounds-what-its-clients-cost-and-is-upgraded-in-place.md`).

Amended by: ADR 0114 (D8): the event journal, its row in section 3 and its re-seal pass in section 4; (D2, D4): a
session's record bound to its machine as well as its key, and the mark of a reader of the journal kept under the entry
of its name (section 3).
Amended by: ADR 0113 (D4, D5): the members of an open machine, their row in section 3.

Amended by: ADR 0116 (D7): the person a member's incarnation acts for, its row in section 3 and its re-seal pass in
section 4; who a fact of the journal was said for, inside its record (section 3); (D5): what a fact of the journal was
decided having read, inside its record (section 3).
Amended by: ADR 0116 (the amendment of 2026-12-28): the secret the addresses of instances name people under, its row in
section 3 and its re-seal in section 4; how an address names the person of a member, kept in the clear (section 3).
Amended by: ADR 0152 (D2, D3): the changelogs of the values a session publishes and the subscriptions to them, their
entries in section 2, their rows in section 3 and their re-seal passes in section 4.
Amended by: ADR 0249 (D7): the rows of a session's tables, their row in section 3; what binds them to their session's
record, section 5; the digest key of each sealing key and what a re-seal pass does with the rows, section 4.

A server keeps its sessions (ADR 0107) with its durable clients' outboxes (ADR 0109, D10), its credentials (D3), its
keys (D7), its key-value feature's values (D13), its audit log (D14), its event journal (ADR 0114), the members of its
open machines with the person each acts for (ADR 0113, ADR 0116) and the values its sessions publish with the
subscriptions to them (ADR 0152) in a store. SCE_MESH.md
section 10.11 asks a host to store a checkpoint encrypted at rest under its own key, since the saved state in it holds
a document's values in the clear. A **sealing store** does that over any store: every value it writes is a sealed
record, and every key it finds a row by is kept as a keyed digest of the key, its **entry**. This document fixes the
bytes, so that a store sealed by one program is opened by another, and the Rust and C++ implementations agree:

- Rust: `sce_rust_crypto::sealed` (`backends/rust/crypto/src/sealed.rs`), whose `Sealed<S>` implements each store
  contract of `sce-rust-session-store` over another implementation of it;
- C++: `SCE::StandardHost::SealedRecord` (`sce/include/host/SealedRecord.h`), the record on libsodium, for an
  embedding that keeps rows of its own (the C++ reference host keeps its keys and tokens in memory and has no store).

## 1. The record

| Bytes | Field | Value |
|---|---|---|
| 12 | magic | the ASCII text `SCE-SEALED-1`, the version of the form |
| 1 | id length | the byte length `n` of the sealing key's id, 1 to 255 |
| `n` | key id | the UTF-8 id of the key that sealed the record |
| 24 | nonce | 192 bits drawn from the operating system's generator for each record |
| rest | ciphertext and tag | the XChaCha20-Poly1305 encryption of the plaintext (`crypto_aead_xchacha20poly1305_ietf` of libsodium, RustCrypto's `XChaCha20Poly1305`), followed by its 16-byte tag |

The **associated data** the cipher authenticates is the record's header (magic, id length, key id), then the store's
name after its byte length in one byte, then the row's entry, which runs to the end:

    associated data = magic || n || key id || m || store name (m bytes) || entry

So a record copied to another row of the store, or to another store, does not open; neither does one changed by a
byte anywhere, nor one opened under another key of the same id. A reader picks the key by the id the record names
and refuses a record that names a key it does not hold.

A random 192-bit nonce sets no bound on how many records one key seals that a server could reach: a 96-bit random
nonce is bounded at 2^32 records per key (NIST SP 800-38D section 8.3), which a server that writes a checkpoint per
input reaches.

## 2. Entries

A row is found by its **entry**, never by its key:

- a key that is text (a session's key, a client's name, a key's id, a generation's identity) is entered as the
  lowercase hexadecimal of the HMAC-SHA-256 of its UTF-8 bytes under the store's **index key**: 64 characters;
- a token's digest (the SHA-256 of its text, D3) is entered as the 32 bytes of its HMAC-SHA-256 under the index key;
- the key of a published value's row (ADR 0152, D2), which is bytes, is entered as the 32 bytes of the HMAC-SHA-256
  under the index key of the CBOR array `[machine: text, session: text, value: text, viewer: text, key: bytes]`, whose
  `session` and `viewer` are the entries of the session's key and of the viewer, a viewer that is the empty text left
  so: equal keys of two changelogs have two entries. The row's bytes are kept as their **digest**, made alike of the
  same five items and the bytes as a sixth, a byte string, so that a store that never sees the bytes still tells a row
  that did not change. The address of a blob the bytes name, which whoever holds the blob can make, is entered as the
  32 bytes of the HMAC-SHA-256 of the CBOR array `[address: bytes]`.

A key that names a person, or is a bearer value, is then never in the clear on the medium; the key itself is inside
the sealed value. The entry of a key is the same in every process that holds the index key, and a store lists its
rows (a session store's `due_before`, the pages of a published value) by their entries.

## 3. What each store seals

Each value is a deterministic CBOR item (RFC 8949 section 4.2.1), the plaintext of the record of its row, sealed for
the store named in the second column with the row's entry:

| Contract | Store name | Entry | Plaintext | Kept in the clear by the wrapped store |
|---|---|---|---|---|
| Sessions (`SessionStore`, ADR 0107) | `sessions` | the entry of the session's key; for a handle of a named machine (ADR 0114, D2), the byte length of the machine's name as an unsigned 64-bit big-endian integer, the name in UTF-8 and then that entry, so a record moved to the equal key of another machine does not open | `[key: text, state: bytes]`, or `[key: text, state: bytes, digests]` while a table of the session has a row (section 5) | the machine, the version, the earliest due, the lease (owner, fence, expiry) |
| Rows of a session's tables (`SessionStore`, ADR 0249) | `session_rows` | the 32 bytes of the keyed digest of three byte strings, each after its length as an unsigned 64-bit big-endian integer: what the session's record is sealed for (the row above), the table's name in UTF-8 and the row's key | `[key: bytes, value: bytes]` | the table's name, which the deployment's document gives, and the row's place in the table's order |
| Pins (`PinStore`, D3) | `credential_pins` | the entry of the client's name | `[name: text, pin: bytes]` | nothing else |
| Tokens (`TokenStore`, D3) | `credential_tokens` | the keyed digest of the token's digest | `[digest: bytes, name: text, issued_ms: uint, expires_ms: uint, sealed: bytes]` | the revocation; the row's name is the entry of the name, which a revocation matches; its moments are 0 |
| Keys (`KeyStore`, D7) | `keys` | the entry of the key's id | `[id: text, label: text, wrapped: bytes]` | the use, the algorithm, the creation, the state; the label is empty |
| The naming key of a key store | `key_naming` | empty | the wrapped naming key's bytes | nothing else |
| Outboxes of a durable client (`SessionStore`, D10) | `outbox` | the entry of the client's name | `[client: text, envelope: bytes]`, or `[client: text, envelope: bytes, sender: text]` for an envelope a session sent, the sender its key | the number, the moment and the sender's entry; the outbox's incarnation and next number. An expiry's note holds the record of the entry it was written for, under the same entry, and names the session it is for by that session's entry |
| Values of the key-value feature (`KvStore`, D13) | `kv_values` | the entry of the value's key | `[key: text, value: bytes]` | the version; a first result of a put-if is kept under its identity's session and invoke, each as its entry, its outcome and version in the clear |
| Rows of an audit log (`AuditStore`, D14) | `audit_rows` | the entry of the stream's name, a colon and the row's sequence in decimal | `[stream: text, entry: bytes]` | the sequence, the moment, the chain (docs/SCE_AUDIT_LOG.md), which a reader verifies without the sealing keys; the head; an append's identity as a first result's is |
| Requests of outbound exchanges (`ExchangeStore`, ADR 0150 D6; ADR 0243 D6) | `exchange_requests` | for an invocation's, the entry of its session, a colon, the entry of its invoke, a colon, the start in decimal, a colon and the incarnation's bytes; for one a call made for the entry of a journal keeps, `entry:` and the CBOR array `[store: text, position: uint, machine: text, seam: text, operation: text]` | `[session: text, invoke: text, request: bytes]`; `[request: bytes]` for the entry of a journal | the moment it was kept at; an invocation's incarnation and start, its session and its invoke each as its entry; the store's identity, the position and the names of the machine, the seam and the operation of the other, which the deployment's documents give |
| Results of invocations that made a blob (`ExchangeStore`, ADR 0153) | `invocation_results` | as an invocation's request's | `[session: text, invoke: text, result: bytes]` | an invocation's incarnation and start, its session and its invoke each as its entry; the blobs it names, as their entries, by the grants of the invocation |
| Checkpoints of an audit log (`AuditStore`, D14) | `audit_checkpoints` | as the row's | `[stream: text, signature: bytes]` | the sequence and the chain |
| Members of an open machine (`MembershipStore`, ADR 0113) | none: no record | the entry of the member's name, by which a write made under its incarnation names it too, and by which a member that ran out is answered (`member_entry`); the entry of the credential the name is held by (`credential_entry`) | none | the incarnation, the low-water mark, the lease's expiry and length and whether a write kept it; an offer's incarnation, expiry and the nonce of the join it answers, a value the instance drew |
| Entries of the event journal (`JournalStore`, ADR 0114) | `journal` | for a session's stream, the entry of its machine's name, a colon, the entry of its key, a colon and the position in decimal; for an observed stream, the entry of its name, a colon and the position | `[kind: uint, first: text, second: text, schema: text, revision: uint, data: bytes]`, and `valid_ms: int` as a seventh item for a fact with a valid time; for a fact said for a person (ADR 0116, D7) eight items, the seventh `valid_ms` or `null` and the eighth `[instance: text, issuer: text, subject: text, proved_ms: uint, method: text]`; for a fact decided having read the journals its session follows (ADR 0116, D5) nine items, the seventh `valid_ms` or `null`, the eighth the person or `null` and the ninth `[[journal: text, through: uint], ...]` in the order the write gave them; `kind` is 0 for a session's entry, whose `first` and `second` are its machine and its key, and 1 for an observed one, whose are the stream's name and the origin id | the position and the recorded moment, the stream's entries and the entry of an origin id, and the horizon; the wrapped store's schema is empty, its revision 0, and it holds no valid time, no one a fact was said for and nothing a fact was decided having read; a reader's mark (`keep_read`, ADR 0114 D4) is kept under the entry of the reader's name, its position in the clear |
| The person of a member's incarnation (`MembershipStore`, ADR 0116 D7) | `member_delegations` | the entry of the member's name, a colon and the incarnation in decimal | `[issuer: text, subject: text, proved_ms: uint, method: text, sealed: bytes]` | the entry of the member's name, its incarnation, mark and lease, the delegation's `until`; the person's subject is the entry of the issuer's length in decimal, a colon, the issuer and the subject, which a revocation and a renewal match; its issuer and method are empty and its moment 0; how an address of the member names the person, 16 bytes of a keyed digest under the secret of the next row, which an append is judged by |
| The secret for the addresses of a membership store (ADR 0116, the amendment of 2026-12-28) | `address_secret` | empty | the secret's bytes | nothing else |
| Keys of the rows of a published value (`ValueStore`, ADR 0152 D2) | `value_keys` | the CBOR array `[machine: text, session: text, value: text, viewer: text, entry: bytes]` of the changelog's names, its session and its viewer as their entries, and the row's entry | `[key: bytes, sealed: bytes]`, `sealed` what the write gave beside the key, empty unless its writer is itself a sealing store | the names of the machine and of the value, the session's entry and the viewer's, the generation, the floor and the version; for a removal's marker, which keeps this record alone, the moment of the removal |
| Values of those rows (`ValueStore`, ADR 0152 D2) | `value_rows` | as the key's | `[bytes: bytes, blobs: [address: bytes, ...], sealed: bytes]` | the digest of the bytes and the entries of the addresses (section 2). The digest is the row's own, so the medium shows that a row was given a value it held before, and not that two rows hold one value; an address has one entry, which the grants of a blob are counted by, so the medium shows which rows name one blob, and not which |
| Subscriptions to published values (`SubscriptionStore`, ADR 0152 D3) | `subscriptions` | the incarnation that made it and its number, each as an unsigned 64-bit big-endian integer | `[machine: text, key: text, value: text, viewer: text, sealed: bytes]` | the incarnation, the number, the names of the machine and of the value, the entries of the session's key and of the viewer |
| Blobs (`BlobStore`, ADR 0153 D8) | `blobs` | the blob's entry (section 2), then its size and the number its chunks are kept under, each as an unsigned 64-bit big-endian integer | `[address: bytes, chunk length: uint, root: bytes]`, the root the Merkle root over the digests of its chunks; `[address: bytes, record: bytes]` for the row another sealing store gives | the blob's entry, its number, its size, the number its chunks are kept under, how many grants name it, and whether it is collected or corrupt |
| The bytes of their chunks (`BlobStore`, ADR 0153 D8) | `blob_chunks` | the number the chunk is kept under, as an unsigned 64-bit big-endian integer, its index as one of 32 bits, and one byte, 1 for the last chunk and 0 for every other | the bytes of the chunk, at most 2^20 | the three parts of the entry, and so how many chunks a blob or an upload has |
| The digests of their chunks (`BlobStore`, ADR 0153 D8) | `blob_digests` | as the chunk's | the SHA-256 of the chunk's bytes | as the chunk's |
| Grants of blobs (`BlobStore`, ADR 0153 D3) | `blob_grants` | the CBOR array `[kind: uint, holder: text, handle: text, blob: bytes]`, the holder's id, the handle and the blob as their entries | `[address: bytes, holder: text, handle: text, actor, sealed: bytes]`, `actor` the person it was given for as a journal entry's is, or `null`, and `sealed` what the write gave beside it, empty unless its writer is itself a sealing store; no record for a grant the wrapped store gives what it keeps under numbers of its own, whose own record names the blob | the kind of the holder, the entries of its id, of the handle and of the blob, and the end of the grant's lease |
| Uploads in progress (`BlobStore`, ADR 0153 D2) | none: no record | none | none | the upload's number, the kind of its holder and the entry of its id, the most bytes it may hold and the end of its lease; the chunks it wrote are records as a blob's are |

A journal entry's position is given inside the transaction that writes it, so its record is made there. A store that
holds no valid time cannot order by one: an answer as of a moment over a sealed journal opens every entry of the
stream at or below the position asked, for each page (`backends/rust/crypto/src/sealed/journal.rs`).

What a record of a published value's row opens to is held to the row it was read from: its key to the row's entry, its
bytes to the digest and its addresses to their entries, and a subscription's names to those it is kept under. One that
differs is refused as a record that does not open is.

A blob's row, a chunk's bytes or a chunk's digest that does not open for its place is what the medium changed, and not a
failure of the store: the blob is answered as corrupt until an upload of its bytes writes
it again (ADR 0153, D5). The address is not known while the chunks of an upload are written, so a chunk is bound to the
number it is kept under, which no other upload is ever given, and the blob's record binds that number to the address. A
record that names a key the store does not hold is a failure, since another process may open it.

A generation of a key is kept under the entry of its identity, naming the entry of its key. What the wrapped store
keeps in the clear is what it compares or sets: a write's version and fence, the index of dues, a revocation, a key's
state.

## 4. The keys

The sealing store's keys are keys of the host's key ring (D7), kept in the store's own key store and wrapped under
the **key-encryption key**, which the program holds apart from the store:

- `index:sealed`, the index key, a MAC key of 32 bytes; it is never rotated, since every entry is made under it;
- `sealing:` and 16 random bytes in hexadecimal, the sealing keys, each 32 bytes for XChaCha20-Poly1305;
- `digest:` and what follows `sealing:` in the id of a sealing key, the digest key of that sealing key: a MAC key of 32
  bytes drawn apart from it, since a key has one use, under which the rows sealed under the sealing key are counted
  (section 5).

These rows are the ones a sealing key store keeps as they are given: a key cannot be sealed under itself, and the
key-encryption key protects them. `SealingKeys::from_keyring` draws the index key and a first sealing key at the
store's first use, and the digest key of every sealing key that has none, as one an earlier build made has; of the active sealing keys, the latest made seals what is written (the greatest id among two made
at one moment).

The key the handles of blobs are made under (ADR 0153, D3), `handle:blobs`, a MAC key of 32 bytes, is kept beside them
whether or not the store seals, its row sealed as any other key's is. It is drawn at the store's first use and never
rotated, since a handle made under another key is another handle.

**Rotation.** `SealingKeys::rotate` makes a new sealing key with its digest key, and retires every other active one with
the digest key of each; a retired key still opens what it sealed, and a retired digest key still counts it. A store given the new keys writes under the new one, and a **re-seal pass** of each contract
writes every row sealed under any other key again through the store's ordinary write: a session's versioned and
fenced put, under a lease the pass takes and gives back (a session another process holds is left for a later pass;
`Sealed::reseal_sessions`); a pin's, a token's, a value's, an outbox envelope's, a note's, an audit entry's, a
checkpoint signature's, a journal entry's, a queued envelope's, an exchange's request's, an invocation's result's, a person's, the secret for addresses', a published row's, a subscription's, a blob's, a chunk's or a grant's replacement from the
bytes it read, every other column kept, so a row another process changed in between is left (`reseal_credentials`,
`reseal_values`, `reseal_outboxes`, `reseal_audit`, `reseal_journal`, `reseal_members`, `reseal_queues`,
`reseal_requests`, `reseal_results`, `reseal_changelogs`, `reseal_subscriptions`, `reseal_blobs`); a key's rewrap (`reseal_keys`). `reseal_sessions` and
`reseal_changelogs` are of the machine the store's handle names, and are run for each. An audit row keeps its chain, which is over the entry the record holds and not over the record, so a
re-sealed stream verifies as before. Once every pass leaves nothing and refuses nothing, no row names the retired
key, and it may be destroyed with its digest key.

The pass over the sessions writes the rows of a session's tables too, up to 256 at a time, each such write with the
session's record, whose digests count those rows under the new key from then on. A pass that ends between two writes
leaves a session that opens, some of its rows under the key before; the next pass goes on with them. A session whose
rows are not the ones its record binds is refused, and left as it is.

## 5. The rows of a session are bound to its record

A session kept by rows (ADR 0249) is its record and the rows of its tables. Each of them says which session, table and
key it is of, and none says when that was true; a session made of rows of two versions never was. So the session's
record holds a **digest** of each table that has a row, and a session whose rows are not the ones the digests were made
of is refused whole, before any of it reaches a machine.

- **The item of a row** is the HMAC-SHA-256 of its entry (32 bytes), its place as an unsigned 64-bit big-endian integer
  and its record, under the digest key of the sealing key the record names. It is of the sealed record and not of the
  value in it: a record is sealed under a nonce of its own, so no two writes add the same item. Its three parts need no
  separator: the entry is of one length, the place is of one length, and the record is what is left. The entry is itself
  a digest of its session, its table and its key each after its length, and the record holds the key and the value as two
  byte strings of a CBOR array, so no part can be read as the end of another.
- **The digest of a table under one sealing key** is how many of its rows are sealed under that key, and the sum of
  their items as unsigned 256-bit big-endian integers, modulo 2^256 (the additive multiset hash of Clarke, Devadas, van
  Dijk, Gassend and Suh, 2003). A table has a digest for each sealing key that has rows of it, and a digest that counts
  no row, whose sum is then zero, is left out.
- **In the record** the digests are `[[table: text, [[key id: text, count: uint, sum: bytes], ...]], ...]`, the tables in
  the order of their names' UTF-8 bytes and the ids in that of theirs. A record that gives them in another order, twice,
  or with nothing counted is refused.
- **A write** takes away the item of each record it replaces or removes, which it reads before the store's transaction,
  and adds that of each it puts. The digests it moves are the ones its process holds from its last write or its load, and
  never read again from the medium. A digest left with no row and a sum that is not zero refuses the write, and so does a
  table that then has another number of rows than the machine counts.
- **A table put in the store in pieces** (ADR 0249, D10) is digested as its pieces are sealed, in the process that seals
  them. The record of the write that names the rows holds the digest, and only rows under the key that seals then are
  named, since a pass that seals again finds no row that is of no session yet.
- **A load** adds up the items of the rows it read and compares every table's digests with the record's.

## 6. What it does not give

Freshness against someone who can write the medium: a row replaced by an earlier sealing of the same row opens, and so
does a session replaced whole, its record with every row of its tables, by what they were at one earlier version. The
lease's fence and the version stop a process that is wrong, not a medium written by hand. Nor does it hide how many
rows a store holds, a session's table included, when each was written, or which session is due when.

## 7. Test vectors

`tests/host_features/sealed_cross_language.json` holds four records (each a key, its id, a nonce, a store's name, an
entry and a plaintext, and the record they seal to), the entries of four keys under one index key, and a token's
entry. libsodium computed them; `backends/rust/crypto/tests/sealed.rs` and `tests/integration/ASealedRecordTest.cpp`
seal each plaintext to its record and open it back, byte for byte, so the two implementations agree.

The fourth, written out: the key `000102...1f` (32 bytes counting up from 0), named
`sealing:000102030405060708090a0b0c0d0e0f`, seals the empty plaintext with the nonce `c0c1...d7` (24 bytes counting
up from `c0`) for the store `key_naming` and the empty entry. Its associated data is

    5343452d5345414c45442d3128 7365616c696e673a3030303130323033303430353036303730383039306130623063306430653066
    0a 6b65795f6e616d696e67

and its record, the header, the nonce and the tag alone, is

    5343452d5345414c45442d3128 7365616c696e673a3030303130323033303430353036303730383039306130623063306430653066
    c0c1c2c3c4c5c6c7c8c9cacbcccdcecfd0d1d2d3d4d5d6d7 cfed5fbb0d7a1159339f296d91269fe1

(spaces and line breaks separate the fields).
