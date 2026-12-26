# What is proven of an optional's present value ends where the optional is stored (SCE_FORGE.md 3.4.1)

The range analysis kept what a guard proved of `kept.value` past `<sce:assign target="kept">`, so an operation on the
new value could be written as proven where only the old one was.

## Who it concerns

It concerns an algorithm that assigns an optional local under a guard on its present value, and then divides by that
value, reads an index at it or stores it in a narrower integer. No document of the repository does, and no generated
code of one changes.

## What to do

- **Such an algorithm that does not declare `may-fail` is refused** at the operation
  (`algorithm/undeclared-integer-failure`). Test the value again past the assignment, or declare `may-fail`.
- **One that declares `may-fail` checks the operation**, which fails as the contract says where the new value makes it
  fail.
