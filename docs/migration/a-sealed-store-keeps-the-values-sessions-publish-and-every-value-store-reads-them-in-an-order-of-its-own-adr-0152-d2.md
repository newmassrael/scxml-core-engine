# A sealed store keeps the values sessions publish, and every value store reads them in an order of its own, ADR 0152 D2

`Sealed` of `sce-rust-crypto` refused a write that gives values (`NoValues`), and a server with `store: sealed` refused
a machine that publishes any (`subscribable:`, `mesh/deploy-invalid-server`). Both take them now. The key, the bytes and
the blobs' addresses of a row, and the session and the viewer a subscription names, are kept in sealed records; the
wrapped store finds and compares them by keyed digests (`docs/SCE_SEALED_RECORD.md`, sections 2 and 3).

A store over keyed digests cannot page by the keys' bytes, so the contract of `ValueStore` no longer promises that
order. A page is read in one order the store fixes and does not say; a row held from a reset's first page to its last is
read by exactly one page, whatever was added or removed around it meanwhile. The rows of a `valueReset` on the wire are
in that order too. The client core of `sce-rust-mesh` holds the rows by their keys and answers them in the order of the
keys, as before.

## Who it concerns

- A deployment whose server's store is sealed, or was left clear because one of its machines publishes values.
- A program that rotates the sealing keys of a store.
- A program that opens a `SqliteStore` file with builds of two versions: the file is brought to layout 25.
- An implementation of `ValueStore` or `SubscriptionStore`, and code that writes `Row`, `ValueRow`, `Removed`, `Named`
  or `Subscription` of `sce-rust-session-store` as a literal.
- A client of its own that reads `valueReset` and relied on the order of its rows.

## What to do

- Set `store: sealed` where it was left out for the values alone. A file written in the clear is not sealed by it: a
  sealed store reads such a row as one it cannot open, as it does a session's, so the server starts on a new file.
- Run `Sealed::reseal_changelogs()`, for each machine's handle, and `Sealed::reseal_subscriptions()` with the other
  passes after a rotation, before the retired key is destroyed. No subscriber is owed anything for a pass.
- Once this build opened a file, open it with no earlier one, which refuses layout 25.
- Write `Row::new(key, bytes, blobs)`, `ValueRow::new(key, version, bytes, blobs)`, `Removed::new(key, version)` and
  `Named::new(machine, key, value, viewer)` in place of the literals. The fields they gained (`sealed_key` and `sealed`
  of a row, `sealed_key` of a removal, `sealed` of a subscription's names) are what a sealing store gives and are empty
  otherwise. Compare two `Named` for the value they name with `Named::is_named_by`, which leaves `sealed` out.
- Keep those fields beside the row, the marker and the subscription in a store of your own, and implement
  `value_rows_after`, `sealed_value_row` and `reseal_value_row` of `ValueStore` and `subscribed_after` and
  `reseal_subscription` of `SubscriptionStore`.
  `value_conformance` and `subscription_conformance` have a function for each: call
  `a_row_held_through_a_reset_is_read_by_one_page_of_it`,
  `what_seals_a_row_is_kept_beside_it_and_replaced_from_what_it_holds` and
  `what_seals_a_subscription_is_kept_beside_it_and_replaced_from_what_it_holds`.
- Put the rows of a `valueReset` in the order you need where you read them.
