# An endpoint for provisioning is a document of the standard library (ADR 0238, step 8)

## Who it concerns

A deployment whose accounts and groups another system writes by SCIM 2.0, a machine that follows them, and a document
that folds, orders or writes a text as a protocol asks. An addition: what was generated before is generated as it was.

## What to do

- **`source: sce:std/scim/provider.scxml`** serves accounts and groups that another system's provisioning client writes
  by SCIM 2.0, as a machine of a generated server behind an `http_api` binding. A deployment declares it with four
  values of `config:` and no code (docs/SCE_SERVER_DEPLOY.md, section 2.8); its bounds are moved by the build's limits
  file. The crate the server is compiled in turns the feature `grammar-text` of `sce-forge-runtime` on.
- **`sce:std/directory/*.scxml`** are the facts it says into the stream the deployment names it the `inbound` of:
  `person_changed`, `person_removed`, `group_changed`, `group_removed`, `member_added` and `member_removed`. A machine
  that follows the stream imports them as its own event schemas. They are of a directory and not of SCIM, so a document
  that takes a directory in by another protocol says the same.
- **`sce:std/text/ascii_lower.scxml`, `sce:std/text/text_before.scxml` and `sce:std/time/utc_timestamp.scxml`** fold a
  text, order two by their bytes, and write an instant as RFC 3339 does. The first two take their bound as an argument.
