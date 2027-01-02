# A C++ payload refusal is no string; a host reads its reason (ADR 0236)

`SCE::Common::EventPayloadRefusal` converted to `const std::string &` wherever one was asked for. The C++ rule set
holds no implicit conversion member (ADR 0236, D1), so the conversion is gone. `reason()` answers the same sentence,
and `==` and `!=` against a `std::string` or a text literal, the refusal on the left, are as they were.

## Who it concerns

A C++ host that reads a deployment's values or an event's data by hand and keeps or passes the refusal as a string. A
generated machine is written with the change, and a host that asks only `empty()`, `code()`, `pointer()`,
`bound()` or `reason()` meets nothing.

## What to do

Write `refusal.reason()` where a `std::string` is wanted: an initialisation, an argument, a `return`, or a
comparison with the refusal on the right of `==`.
