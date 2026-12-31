# A gate may ask a read for whom it quotes (ADR 0194, A1)

A machine that judged its caller's credential itself asks another for a page of a view that has a viewer, and quotes the
caller beside its request.

## Who it concerns

A Rust host whose machine is such a gate, a deployment that lets one read, and a host that matches every
`RouterError`.

## What to do

- `RouterError` has two variants more: `QuoteNotTaken { peer, event }`, an envelope that quoted a principal where no
  quote is taken, which was dropped; and `RequestNotQuoted { target, reason }`, a request the host's `Quoter` said must
  not leave.
- A gate gives its endpoint a `Quoter` (`Endpoint::set_quoter`), which answers for each request it starts whom it is
  asked for: `Quoted::Principal { issuer, subject }`, `Quoted::Single { kind }` for a kind of one principal such as
  `anonymous`, nobody, or a reason not to send it. A host that drives a `Router` calls `invoke_quoting`. The binding
  must be `https`.
