# A C++ test suite's selection and input reader are `std::function`s (ADR 0242)

`SCE::Test::Selection` (`test/Suite.h`) and `SCE::Test::InputReader` (`test/Trace.h`) were pointers to functions. Each is
now a `std::function` of the same signature, so that a suite read from an image can give one that holds its data.

## Who it concerns

A C++ program that holds one of the two in a variable of its own declared as a function pointer, or compares one with a
function. The generated tables, and a program that only calls them or passes them on, are not concerned.

## What to do

Hold the value as `SCE::Test::Selection` or `SCE::Test::InputReader`. To ask which function a reader holds, compare what
`reader.target<decltype(&input)>()` points at with `&input`. A test for the absence of a selection is
`!selection`, as `Execute::isSelected` does.
