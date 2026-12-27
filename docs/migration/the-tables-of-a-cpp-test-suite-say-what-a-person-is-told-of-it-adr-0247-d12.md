# The tables of a C++ test suite say what a person is told of it (ADR 0247, D12)

The unit of a generated C++ suite now holds what its documents tell a person: the version its author gave it, the digest
of the documents it was generated from, the words that tell what each module parameter is and whether it is a secret,
and what each test case is to show. A test manager shows these to whoever chooses a test case and fills in its values.

## Who it concerns

It concerns who generates a test suite for C++ and compiles it against the test profile's runtime
(`sce/include/test`). Tables written by hand compile as before: each new member has a default, or is empty where it is
not set. The units of the other backends are as before.

## What to do

Regenerate each suite's and each test case's unit with the runtime of the same commit. A unit of an earlier generator
compiles against the new runtime and says nothing of itself: `Suite::version` and `Suite::sourceHash` are empty. A unit
of the new generator does not compile against an earlier runtime, which has neither.

To say the same in tables you write by hand:

```cpp
suite.version = "1.2.0";
suite.sourceHash = digest;  // 64 lower-case hex digits
SCE::Test::ModuleParameter{id, type, defaultValue, "What it is, for a person.", /*secret=*/true};
SCE::Test::TestCase{name, configuration, machines, parameters, inputs, "What it is to show."};
```
