# Upstream's Zenoh client dials its router once

The session of `UpstreamClient` ends when its link to the router closes. Until now upstream's library dialed the router
again by itself as the link closed, with no wait, and declared the machine's presence again there, up to 50 ms before
the client had noticed and closed the session. A router that was back within that time announced the machine to every
other one and then took it back, though the machine's binding was over (SCE_MESH.md §20.3). A link that was made again
to the same router within those 50 ms was not noticed at all, and the binding was never told that its session had ended.

## Who it concerns

- A Rust host that opens the Zenoh binding on upstream's client: `sce_rust_mesh::zenoh::open`,
  `UpstreamClient::connect`, or `reconnect::open_reconnecting` over them.
- Whoever implements `ZenohClient`, in Rust (`sce_rust_mesh::inbox`) or in Swift (`SceMesh`).

A machine generated for C++ with a `zenoh_keyexpr` binding is not concerned: its transport is another one.

## What to do

- A host that uses `open_reconnecting` changes nothing. One that uses `open` reads
  `ZenohEvents::session_ended` after every loss of the link, also one the router came back from at once, and opens a
  new binding, as it already did for a router that was away for longer.
- A configuration whose `mode` is not `client` is refused by `open` and `UpstreamClient::connect` as
  `ZenohError::Session`, before anything is dialed. Upstream's own default, where `mode` is left out, is a peer. Start
  from `client_config`, or set `mode` to `client`.
- A client of your own never declares a presence token again on a session other than the one it was declared on, also
  not for the moment until it has noticed that its session ended. `declare_presence` and `on_session_end` say so now;
  the scenario `a_machine_that_loses_its_session_comes_back_and_resyncs` of the conformance kit asserts it as before.
- A program that also uses the `zenoh` crate itself builds it with the feature `internal` from now on, since cargo
  builds one `zenoh` for both. In the version pinned here the feature only adds items and makes private ones public:
  nothing a session does is compiled differently. One added name can stop a call from compiling: a key expression now
  has a `strip_prefix` of its own, which takes a key expression and answers a list, where it had `str`'s through its
  text. Write `key.as_str().strip_prefix("...")`.
