# A flag whose carrier the value does not hold has no accessor (ADR 0081 §3)

## Who it concerns

It concerns a codec with a `<sce:flags>` that is the whole tag of its variant (`tag="head"` with no `tag-except`), or
the whole length or count of another field. The repository has no such codec.

## What to do

- **C11, C++, Go, Kotlin and Python print no getter and no setter of its flags.** The value holds no number of such a
  carrier: the encode takes it from the arm, or from the content. The accessors read a member the value does not have,
  so the code of the first four did not compile, and the methods of Python raised `AttributeError`.
- **Ask the arm the value holds, or the tag of its default arm, in place of a flag of the tag**, and the length of the
  content in place of a flag of a length.
- Rust keeps the accessors it had, those of a carrier its struct holds, and Swift presents a flag as a property as
  before.
