# A machine says that a person stands no more (ADR 0238, step 8, item 14)

## Who it concerns

A deployment whose machines act for persons, one machine of which learns that a person stands no more. An addition:
what was generated before is generated as it was, and no signature changes.

## What to do

- **`<send type="sce:revocation" event="person.revoked">`** of `sce:std/auth/person_revoked.scxml` ends every
  incarnation that acts for the issuer and the subject it names, in the write that keeps the state that says so. It is
  for a machine a deployment serves as a keyed pool, in Rust; docs/SCE_ACCEPTED_SUBSET.md section 2.15 has its
  refusals. A pool serves it, so a host registers nothing.
