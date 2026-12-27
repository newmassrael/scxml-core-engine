# An instance of an open machine leaves at its server, ADR 0117

`DELETE <base_path>/sce-mesh/<version>/<machine>/<instance>` under the incarnation in `If-Match` ends that incarnation
(SCE_MESH.md section 22.4): from the answer on the instance is given nothing more, and its place among `max_instances`
is free. The sessions that bind it are told by the next sweep, as they are of a lease that ran out; a generated server
makes one at most a tenth of a second after its clock's last pass (docs/SCE_SERVER_DEPLOY.md section 2.5). An offer
named so is withdrawn, so a proof or an exchange that arrives after the leave confirms nobody. The answer is `200`, or
`412` where the server held no such incarnation. Such a request was answered `405` before.

A request's method is part of what a signature covers and is no longer `POST` alone: `HttpsRequest` and `Answered` say
it, and `RequestSigner::sign`, `RequestKey::prepare` and `RequestSignature::verify` take it (`RequestMethod`). The
bytes an exchange is signed over are the same. `MembershipStore::end_revoked` with `Revocation::Incarnation` withdraws
the offer of that incarnation too.

## Who it concerns

A program with an adapter of the HTTPS port, a host behind `HttpsServer` or a membership store of its own, and one that
signs or verifies requests itself; a proxy in front of a server that lets `POST` and `GET` through and nothing else.

## What to do

- An adapter: send `request.method.name()` in place of `POST`, and run `a_request_is_carried_by_its_method` of the
  conformance kit with the others.
- A host that hands the exchanges of instances to a pool: call `Pool::end_members` on its clock loop, as it has to for a
  lease that ran out, and run the sessions it names. Without it they bind the instance until they are next loaded.
- A store: remove the offer of a `Revocation::Incarnation` in the write that ends its member, and run
  `an_incarnation_given_up_is_ended_before_it_is_confirmed_too` of the kit with the others.
- Where you make an `HttpsRequest` or an `Answered`, or sign or verify: give `RequestMethod::Post`.
- A proxy: let `DELETE` through under `<base_path>/sce-mesh/`. Without it whoever signs out stands until their lease
  ends.
