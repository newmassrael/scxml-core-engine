# The rows of a sealed session are bound to its record (ADR 0249, D7)

A sealing store (`sce_rust_crypto::sealed`) keeps the tables of a session by their rows: each row a record under an
entry, and a digest of each table inside the session's record. A session one of whose rows was put back, taken out or
moved from elsewhere on the medium is refused whole. The digests are made under a key of their own for each sealing key.

## Who it concerns

- Whoever makes `SealingKeys` from keys of their own with `SealingKeys::new`.
- Whoever matches `SealError` by its variants.
- Whoever lists or backs up the keys of a sealed store.

A program that reads its keys with `SealingKeys::from_keyring` is written as before, and no record a store holds is
written again: a session with no rows has the record it had.

## What to do

- Give `SealingKeys::new` a `SealingKey` for each id, `SealingKey::new(seal, digest)`: the sealing key as before, and a
  second key of 32 bytes drawn apart from it. Keep the two together, since the rows sealed under the one are counted
  under the other.
- Take `SealError::Unbound` as you take `SealError::Refused`: the session is not the one that was written. It names the
  table.
- Expect a key `digest:<hex>` in the `keys` table for each `sealing:<hex>`. The first start of this build draws those
  a store has none of. A rotation retires the two together, and the two are destroyed together.
