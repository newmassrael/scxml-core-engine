# A server may require a proof of a person of every instance, ADR 0116

The terms of the people behind instances are given for each open machine, and say whether an instance may act for nobody.
Where a proof is required, a join that announces none is answered `401` with `SCE-Signature error="proof_required"`,
apart from `invalid_proof`; a member that acts for nobody, made before, is fenced with `412` and renewed no more. What
came of each proof is counted by `sce_server_person_proofs_total{outcome}` and told to no client.

## Who it concerns

A program that calls `HttpsServer::keep_principals`, builds a `Terms` of the membership store, or implements
`MembershipStore` without the library's judgement; and whoever reads a server's metrics.

## What to do

- Give `keep_principals` a `Login` for each open machine, by its name: `[("phone".to_string(), Login { login_ms,
  person_ttl_ms, proof: PersonProof::Accepted })]` is what one `Login` said before. A machine left out keeps no people.
- Write `proof_required: false` where you make a `Terms`.
- Hold a store of your own to `a_member_acts_for_a_person_where_a_proof_is_required` of the conformance kit.
- Under `PersonProof::Required` an instance joins by a page's node or a Rust client that asks for a person, or by a
  client of your own; a C++ client brings no proof.
