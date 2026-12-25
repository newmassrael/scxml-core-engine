# The endpoint for provisioning turns out who an account no longer vouches for (ADR 0238, step 8, item 14)

## Who it concerns

A deployment that serves `sce:std/scim/provider.scxml`, and a program that ended those delegations itself. No signature
changes.

## What to do

- **`sce:std/scim/provider.scxml`** says a revocation of an account that is removed, made inactive or given another
  subject, so a deployment whose machines keep their members in the store of the endpoint has nothing to do for it
  (docs/SCE_SERVER_DEPLOY.md, section 2.8). A program that ended those delegations itself, as it followed the stream,
  does so no more: they are ended before the client that asked for the change is answered.
