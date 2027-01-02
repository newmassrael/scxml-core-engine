# A C++ payload refusal's sentence is read from a named refusal (ADR 0236)

`reason()` and `pointer()` of `SCE::Common::EventPayloadRefusal`, and `path()` and `pointer()` of
`SCE::Common::EventPayloadValue`, answer a reference into the object. On a temporary that reference dangled once the
statement ended, so the four are deleted for an rvalue.

## Who it concerns

A C++ host that calls one of the four on what a function has just answered, as
`Deployment::read(text, values).reason()` does. A call on a named object is as it was, and so is a generated machine.

## What to do

Keep the object first: `const auto refusal = Deployment::read(text, values);`, then `refusal.reason()`.
