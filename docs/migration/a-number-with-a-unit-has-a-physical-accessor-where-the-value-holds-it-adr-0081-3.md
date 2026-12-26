# A number with a unit has a physical accessor where the value holds it (ADR 0081 §3)

A codec field with `sce:quantity` has a getter and a setter of its physical reading, over the raw number the value
holds. They are printed by the rule the accessors of a flag follow: where the value holds the number, always.

## Who it concerns

A codec with `sce:quantity` on a field that `sce:present-if` gates, or on one that is the length or the count of
another. The repository has no such codec.

## What to do

- **A gated field has no physical accessor on any backend.** The value holds an optional number of it, which the
  accessors read as a number, so the code compiled in Python alone, where the getter raised `TypeError` on a value
  without the field. Read the field, and convert the number where it is present: `raw * scale + offset`.
- **C11, C++, Go, Kotlin and Python print none for a length or a count.** Their value holds no such number, which the
  encode takes from the content, so the code did not compile, and in Python the getter raised `AttributeError`.
  Convert the length of the content.
- **Rust keeps the accessor of a length**, but for one whose content a gate decides, which it never printed.
- **A C11 value holds the fields one gate decides as the arm of the gate where one of them has a unit too**, as it holds
  them without one. It held each as a member of its own, and the encode wrote the length the value stated. Read and set
  the arm; the encode takes the length from its content.
