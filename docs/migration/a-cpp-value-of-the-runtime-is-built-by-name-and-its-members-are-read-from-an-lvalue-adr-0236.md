# A C++ value of the runtime is built by name and its members are read from an lvalue (ADR 0236)

The C++ rule set holds no implicit conversion member and no member that hands out a reference into a temporary
(ADR 0236, D1). Two things no longer compile:

- A conversion by itself into `SCE::Event`, `SCE::Core::EventMetadata`, `SCE::ScheduledRoute`, `ScriptArray` or
  `ScriptObject`: a string passed where an event is wanted, or `ScriptArray values = {a, b};`.
- A getter of `SCE::Event` (`getName`, `getType`, `getSendId`, `getOrigin`, `getOriginType`, `getInvokeId`,
  `getTypedData`), `SCE::Core::RunTrace::steps` or `SCE::Core::HostInvokeLedger::starts` called on a temporary.

## Who it concerns

A C++ host that builds these values itself, or reads a member of one it does not keep. A generated machine meets
neither.

## What to do

Name the type: `ScriptArray values{a, b};`, `SCE::Core::EventMetadata("go")`. Give a temporary a name before
reading from it, and copy what must outlive it.
