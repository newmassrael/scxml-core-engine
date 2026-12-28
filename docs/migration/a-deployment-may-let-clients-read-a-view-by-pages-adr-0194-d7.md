# A deployment may let clients read a view by pages (ADR 0194, D7)

A machine entry of deploy.yaml may carry `readable:`, the views of the machine whose pages its host answers requests for,
each with the request and the open machines whose instances may ask.

## Who it concerns

An author of a Rust keyed pool that holds a view with a page (`<sce:page>`) and no viewer, and a host that drives a
generated machine without the pool. A deployment that does not write the key builds what it built.

What is said below of the pool concerns every host of one (crate `sce-rust-mesh`), whether its deployment writes the key
or not.

## What to do

- Write `readable:` with `value` (the variable that holds the view), `event` (the whole name of the request,
  `service.request.<name>`) and `audience` (a list of open machines), and `waiting_reads` exactly where the machine's
  `sessions:` names a `position_from`.
- Import into the machine's document the schema of the request, which declares the view's parameters, `after` (an optional
  value of the page's seek key) and `limit` (an unsigned integer), and the schema the view's page is, whose event is
  `service.response.<name>`. Take no transition on the request.
- A client writes the request, and reads the page, as every payload is written: `after` is `null` for the first page and
  never a key left out, and a 64-bit integer is the text of its digits.
- A client reads the answer `NotFound` with the reason `no-session` as "nothing yet": no request has begun a session of the
  key it asked of, and a read begins none.
- What does not fit is refused as `view/readable-mismatch`, where the deployment is read or where the machine is
  generated with it.
- A host asks the machine by `PersistentPolicy::answer_read(engine, event, data)`, which answers the page as JSON, the
  refusal of data that is no value of the request's schema, or `None` for an event the deployment lists no view under.
- A pool of `sce-rust-mesh` answers the requests its peer table lists: `peers::Sessions` has the field `readable`, empty
  in a table written by hand that lists none, and a `SessionMachine` written by hand answers by `answer_read`. The
  envelope of such a request is on no path to the machine: it is answered between two macrosteps and nothing of it is
  kept.
- A pool begins no session for what it tells one itself: a tick, a link's readiness, a member's standing or end, or a
  note, left waiting for a session as it ended. Until now one of them started the session of that key again, which was
  saved and sent what its first step sends. A session begins at an envelope, an entry of a followed journal, a row of a
  queue, or its start with the server.
- `pool::Fate::Refused` is `Fate::Answered`: the pool has an answer of its own for the request, a refusal or a page.
- The counter `sce_pool_sheds_total` has the reason `waiting_reads`.
- `resolve_keyed_pool_following` of the crate `sce-gen-emit` takes the requests the host answers as its last argument.
