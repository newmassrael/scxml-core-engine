# A generated C++ policy holds each text only once it has one (ADR 0256, amendment of 2027-01-01)

The texts a statechart's policy held as `std::string` members (the fields of the event being dealt with, the ids a
parent gave it, the endpoint a deployment declared) are `SCE::Core::HeldText` members, from
`sce/include/core/HeldText.h`. Building a policy constructs no string. `engineRun()` on a temporary policy, `const`
or not, does not compile.

## Who it concerns

- Host code or tests that read a text member of a generated policy, such as `getPolicy().pendingEventData_`.
- Code that calls `engineRun()` on a temporary policy.
- A build that copies the runtime headers file by file.

## What to do

Read a held text with `text()`, which answers a `const std::string &`; `empty()`, `clear()` and assignment from a
string are as before. Take the runtime headers of the same pin as the generated code.
