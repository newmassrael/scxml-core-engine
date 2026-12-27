# A port of proofs says why it judged none, ADR 0116

`ProofError::Unavailable` and `Proved::Unavailable` of `sce_rust_mesh::https::principal` carry an `Unjudged`: the port was
busy, its identity provider did not answer, it refused the server's credentials, or it does not do what is asked of it.
`ProofRefused` has one variant more, `Code`: the identity provider did not redeem the code a proof carried. The answers
of the wire are as they were.

## Who it concerns

A host with an `IdentityProof` of its own, or one that matches either enumeration.

## What to do

- Return `ProofError::Unavailable(Unjudged::Unreachable)` where a provider did not answer, and one of the other three
  where it is the truth.
- Return `ProofRefused::Code` for an authorization code the provider refused (`invalid_grant`), where `Malformed` was the
  nearest before.
- Add an arm for `Code` to a `match` over `ProofRefused`.
