# The default of a module parameter of an enum names one of its variants

## Who it concerns

It concerns a `test-suite` whose `<sce:module-parameter type="enum:X">` has
a `value` that is the name of no variant of `X`. It was accepted before: the unit of the suite held the text as the
parameter's default, and the TTCN-3 export wrote it as the default of a type that has no such value.

## What to do

- The suite is refused with `test-profile/literal`, at the parameter's line, naming the variants the enum declares.
  Write the name of one of them, or leave the `value` out: the parameter then has no default, and a test case that
  reads it ends with `error` unless its run is given a value.
