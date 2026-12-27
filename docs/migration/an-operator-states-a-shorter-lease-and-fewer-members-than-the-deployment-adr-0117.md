# An operator states a shorter lease and fewer members than the deployment, ADR 0117

The configuration of a generated server takes `members.<machine>.lease_ms` and `members.<machine>.max_instances` for each
open machine a machine of it is bound to, each at most deploy.yaml's (docs/SCE_SERVER_DEPLOY.md section 2.7). One that is
left out is deploy.yaml's, so a configuration written before means what it meant.

The store holds a generated server to the greatest `max_instances` its sessions were built for. A server built with a
smaller one is refused at its start, with the status 78, while the store holds a session of the machine: its sessions
would not load where one of them holds more. A store kept before holds the number of the first start after this change.

`sce_rust_server::Declaration` has a field `members`. `Settling::replaces` is `Settling::changes`: a value changes on
purpose (`Changes::OnPurpose { replaces }`, as before) or is a number that only grows (`Changes::Upwards`).

## Who it concerns

An operator of a generated server whose machine is bound to an open one; a program that writes a `Declaration` or calls
`MembershipStore::settle` itself; and a membership store of its own.

## What to do

- To take fewer members than before, keep the number of deploy.yaml and state the smaller one in the configuration.
- Where you write a `Declaration`: `members: &[]` for a server bound to no open machine, or build the server again from
  its deployment.
- Where you settle a value: `changes: Changes::OnPurpose { replaces }` in place of `replaces`.
- A store: judge a value of `Changes::Upwards` as `MembershipStore::settle` says, and run
  `a_number_settled_as_the_most_shrinks_only_where_no_session_is_kept` of the kit with the others.
