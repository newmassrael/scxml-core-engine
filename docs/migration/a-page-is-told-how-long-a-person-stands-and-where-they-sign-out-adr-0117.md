# A page is told how long a person stands and where they sign out, ADR 0117

What `GET <base_path>/sce-mesh/login/<machine>` answers has three members more: `offer_ms`, how long an offer waits for
its proof, `person_ms`, how long the person then stands, and `logout`, the address that signs the person out at the
identity provider, or `null` where it publishes no `end_session_endpoint`. A configuration may name
`identity.signed_out`, the address the provider sends a person to who signed out there.

## Who it concerns

A page that reads that answer and refuses a member it does not know; a program with a port of proofs of its own; a
program that makes the `Settings` of `OpenIdConnect` itself.

## What to do

- Write `logout` where you make a `SignIn`: the whole address a page goes to, or `None`.
- Write `signed_out: None` where you make a `Settings` or an `IdentityConfiguration`, or the address your provider has
  registered for it.
