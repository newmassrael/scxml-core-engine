# A browser node signs a person in and out, ADR 0117

A page's node (`backends/rust/browser-node/js/node.mjs`) brings the proof of a person. Its settings say
`person: "required"` or `"accepted"`, as `members.person.proof` of its machine does. `node.signIn()` answers the address
of the identity provider, `takeRedirect()` of the module takes the answer out of the page's address, and `startNode` is
given it as `redirect`. `node.signOut()` ends the person's time here and at the server, and `node.uncarried()` answers
how many events the server does not hold yet.

The node publishes new events: `person_needed`, `signed_in`, `signed_out`, `person_ended`, `cancelled`,
`not_signed_in`, `not_fresh`, `proof_refused`, `provider_away`, `offer_ended` and `stale`. A page opened while another one of
its origin speaks is given what that one shows, its snapshot and its values, and no longer waits for the next change.

A store a host gives the node (`platform.openStore`) makes each change of the membership by one method, `change(step)`,
in place of `keepNonce`, `keepOffer` and `keepFenced`: it hands `step` the row and the number of envelopes accepted under
its incarnation, keeps the row it answers, and lets go of what was kept under the incarnation where it says so, in one
transaction. `accept` takes a third argument, the incarnation the server answered for, and keeps nothing under a
person's incarnation that is another. The row has more members, and `membershipOf(row)` completes an older one.

## Who it concerns

A page whose instances are to act for people, and a host that gives the node a store of its own. The store in IndexedDB
reads what an earlier version kept.

## What to do

- A page that signs people in: call `takeRedirect()` before any other script runs, give the node what it answers, and
  show who stands by `signed_in` and the endings by the others. Serve the page of the redirect with
  `Referrer-Policy: no-referrer`.
- A store of your own: write `change` as the kit's store in memory does (`backends/rust/browser-node/kit/memory.mjs`), and
  take `accept`'s third argument.
