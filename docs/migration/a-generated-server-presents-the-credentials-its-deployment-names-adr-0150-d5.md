# A generated server presents the credentials its deployment names, ADR 0150 D5

An exchange may name a credential, which the host writes into the request and no document holds. A server the build
generates had no place to state one or to say where its secret is kept, so every exchange that named one was answered
`credential_refused`.

## Who it concerns

- A deployment whose machines or seams call a server that asks who calls it, through a generated server.
- A program that provisioned a credential by hand into the store a generated server now opens: the first start on a
  configuration that names the credential replaces that row, whose given secrets the store cannot tell.
- An implementer of `OutboundCredentialStore`: the trait has one more method, `provision_outbound_first`.
- A program written by hand has nothing to do.

## What to do

- Write `servers.<name>.credentials.<credential>`: its `kind`, its `origins`, and what the kind asks
  (docs/SCE_SERVER_DEPLOY.md, section 2.6). A server that makes no exchange is refused one.
- Say in the server's configuration where the secret is kept: `credentials.<credential>.secret`, and `refresh_token`
  for `oauth2-refresh`, each `{"file": <path>}` or `{"variable": <name>}`. A server whose deployment names a
  credential and whose configuration does not is refused at its start.
- Give a refresh token no process has redeemed. One provisioned by hand and since rotated is spent: obtain another
  before the first start.
- Implement `provision_outbound_first(name, secrets)` in a store of your own: write the row only where the name has
  none, in one write, and answer the generation written or `None`. The kit
  `outbound_credential_conformance::a_first_provisioning_is_made_only_where_none_is` holds it.
- In a program written by hand that provisions at every start, call `keep_credential_provisioned` in place of
  `provision_credential`, which takes a rotated refresh token back to the spent one.
