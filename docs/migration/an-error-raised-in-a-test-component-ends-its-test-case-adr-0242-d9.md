# An error raised in a test component ends its test case (ADR 0242, D9)

## Who it concerns

Whoever runs a test component whose document can raise `error.execution`: an
operation past its type's bound, a value that is not of its type, or a `cond`
that cannot be evaluated.

Such a run used to queue the event in the component's machine, which had no
branch for it, so the component went on, and a `cond` that could not be
evaluated counted as false. It now ends the test case with `error` at the point
the event is raised, and nothing after it runs or is logged. No component is
created once a run has ended with `error`.

## What to do

- A document that relies on a `cond` that cannot be evaluated counting as false
  states the bound it means in the `cond`.
- Expected logs of a test case that raises the error change: they end with the
  component's `verdict-set` of `error` and `test-case-ended`.
- Regenerate your test units together with the runtime.
