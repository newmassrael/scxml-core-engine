# The one read of the views of a shape is held or called as the compiler decides (ADR 0225, D4)

The generator printed the body two views or more read, in a set's `shared_bodies` module, as `#[inline(never)]`, so
each of those views' reads was a call of it. It is `#[inline]` now. The values a read answers, its refusals and their
order, and the entries a hook is shown are the same.

## Who it concerns

A consumer that generates Rust with views from a set in which two views have one shape, and that holds its build to
the speed, the size or the stack of those reads. No name and no signature a consumer writes changes: the types named
`ShapedView<DIGEST>` are private to the generated module, and their digests are new, since the digest is of the text.

## What to do

Regenerate. Then measure what you hold the build to, since the compiler now chooses:

- A read that was a call is, in the builds measured (fat LTO, one codegen unit, `opt-level` 3 and `"s"`), held in
  its view's read, and the calls are gone.
- An image that reaches several views of a shape holds the body once for each, and may be larger by some hundreds of
  bytes, its reader's frame by some tens. An image that reaches one view of a shape is smaller by the call.
