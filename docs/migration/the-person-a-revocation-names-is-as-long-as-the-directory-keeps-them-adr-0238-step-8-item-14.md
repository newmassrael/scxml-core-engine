# The person a revocation names is as long as the directory keeps them (ADR 0238, step 8, item 14)

The issuer and the subject of `sce:std/auth/person_revoked.scxml` are bounded by the limits `directory_issuer` (1024)
and `directory_subject` (256), as the records of `sce:std/directory` are. They were fixed at those numbers, so a build
that raised either limit could not generate `sce:std/scim/provider.scxml`.

## Who it concerns

A build that gives either limit a number of its own and has a machine that says a revocation. One that gives neither
generates what it did, beside the names of the two limits.

## What to do

- Raised: the provider generates, and nothing else is needed.
- Lowered: a machine of your own that hands `issuer` or `subject` a longer text is refused where it says the revocation.
  Bound the variable by the same limit, `string[directory_issuer=1024]` or `string[directory_subject=256]`.
