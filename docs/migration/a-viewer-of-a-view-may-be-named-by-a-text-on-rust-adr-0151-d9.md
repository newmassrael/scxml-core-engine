# A viewer of a view may be named by a text on Rust (ADR 0151, D9)

The Rust unit of a view with a viewer whose relations name a person by a text, or by bytes, did not compile: the type
of the viewer's identity named a storage the unit does not have. The identity is now lent, `<View>Viewer` being `str`
or `[u8]`. The unit also reads which viewer a principal is, by the subject its issuer gave it.

## Who it concerns

A Rust host of a view with a viewer. A view of a number is written as before, with one method more.

## What to do

- Hold a viewer named by a text by a `&str`: `machine.hold_<view>("ann")`, or `<View>::viewer_atom("ann")` of the
  circuit itself.
- `<View>::viewer_of_subject(subject)` gives the viewer that a principal's subject names, and nothing where the subject
  is no identity of a viewer: a text that is empty or longer than the type of the identity allows, or for a number any
  other spelling than its decimal digits. A view whose viewers are of another type than a text or an unsigned integer
  has no such method.
