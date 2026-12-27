# A generated server proves the persons its instances act for, ADR 0116

A server of `servers:` serves a machine that reads the person an instance acts for (`sce:principal`), which was refused as
`mesh/codegen-server-unsupported`. It judges the proofs by OpenID Connect, at the one provider the member `identity` of its
configuration names. The open machine says how long an offer waits for its proof and whether every instance needs one:
`members.person: { login_ms, proof: required | accepted }`.

No client SCE generates joins with a proof yet. A build of a server that requires one says so.

## Who it concerns

A deployment with an entry of `servers:` whose machine is bound to an open machine under `authenticator: key` with `sign:`,
`verify:` and `receipt: durable`, whether or not its document reads a person: without `members.person` it is refused now, as
`mesh/deploy-invalid-members`. A program written by hand is generated as before.

## What to do

- Write `members.person` on the open machine. `accepted` goes on taking the instances that prove nobody.
- Register the server at the identity provider, and write `identity` into the configuration of each installation; its
  schema is written beside the program (docs/SCE_SERVER_DEPLOY.md section 2.7).
- In a `Declaration` of `sce-rust-server` written by hand, state `people: &[]`.
