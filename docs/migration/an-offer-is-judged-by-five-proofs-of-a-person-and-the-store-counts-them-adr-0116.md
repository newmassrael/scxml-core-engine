# An offer is judged by five proofs of a person, and the store counts them, ADR 0116

A proof about to be judged for an offer is counted in the store (`MembershipStore::judge_offer`), and the one past five
ends the offer: the exchange is answered `412`, and the client joins again. An exchange that carries no proof counts for
none. The SQLite store is of layout 26, which a build before it refuses.

## Who it concerns

A host with a membership store of its own, or with one that wraps another; and a host whose pages let a person try again
under one offer.

## What to do

- Implement `judge_offer` and hold it to `an_offer_is_judged_by_as_many_proofs_as_may_be` of the conformance kit; a store
  that wraps another passes it on under the entry it keeps the member by.
- Write `judged: 0` where you make an `Offer`.
- Join again after a `412` to an exchange that carried a proof, as after any other.
- Before the update, see that nothing needs the build before it: it refuses the file once this one opened it.
