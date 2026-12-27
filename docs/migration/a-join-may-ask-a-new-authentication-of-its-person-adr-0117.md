# A join may ask a new authentication of its person, ADR 0117

A join that says `Sce-Mesh-Joining: fresh-proof` is offered an incarnation that takes only a proof of an authentication
made since the offer. A proof that is good and older is refused `401` with `SCE-Signature error="not_fresh"`, apart from
`invalid_proof`, counted as `not_fresh` in `sce_server_person_proofs_total` and said in the server's log.

`identity.max_age_s` is measured from the offer too: an authentication made since it is taken however long the person
took, and one from before it only within that age. With `0` everyone authenticates anew at every sign-in. A proof past
the age, which was `invalid_proof` and counted as `time`, is `not_fresh`. A configuration that states `0` was refused at
the start until now.

`IdentityProof::verify` is given an `Awaited` in place of the challenge alone: the challenge, when the offer was made
and whether a new authentication was asked for. `Joining` has a third variant, `Judging::Counted` says both of the
offer, and `Offer` holds the moment it was made. The SQLite store is of layout 28, which a build before it refuses.

## Who it concerns

A host with a port of proofs of its own, or with a membership store of its own; a page or a dashboard that reads why a
proof was refused; a deployment whose devices several people share.

## What to do

- Take `awaited: &Awaited<'_>` in `verify`, read `awaited.challenge` where you read the challenge, refuse with
  `ProofRefused::NotFresh` where `awaited.takes(..)` says that the authentication is too old, and run
  `a_proof_from_before_a_fresh_offer_is_refused` of the kit with the others.
- Keep `Joining::FreshProof` and `offered_ms` with an offer, answer both in `Judging::Counted`, and write
  `offered_ms` where you make an `Offer`. `Joining::awaits_a_proof` answers what a comparison with `Joining::Proof` did.
- Give `Edge::join` whether the proof is to be of a new authentication: `false` is what it did before.
- Read `not_fresh` beside `time` where a chart counts people who were refused for their age.
- Set `identity.max_age_s` to `0` where several people share a device (docs/SCE_SERVER_DEPLOY.md, section 2.7).
- Before the update, see that nothing needs the build before it: it refuses the file once this one opened it.
