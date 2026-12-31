# A deployment may say who vouches for each kind of viewer (ADR 0194, A2)

A view whose viewers are principals of several kinds may be listed `readable:`: `kinds:` gives each kind the issuer that
vouches for it, one to one, and a request is answered with the page of the kind the asking person's issuer vouches for
and of the person's subject.

## Who it concerns

An author of a deployment that lists such a view, and a Rust host that drives a machine's reads by hand
(`PersistentPolicy::hold_reader`, `answer_read`).

## What to do

- Write `kinds: { user: "https://id.example", license: "https://licenses.example" }` beside `viewer: principal`, for
  each kind the view names and no other. A view of `person` or `instance` writes none.
- A kind written `single`, or two kinds of one issuer, is refused (`view/readable-mismatch`): under
  `viewer: principal` a viewer is who a proof names, and its issuer is all that tells its kind.
- `saved_state::Reader` has one field more, `principal`; write `..Reader::default()` for what a host is not told.
- `sce_rust_mesh::peers::ReadAs` has one variant more, `Principal`.
