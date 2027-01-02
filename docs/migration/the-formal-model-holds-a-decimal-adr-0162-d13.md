# The formal model holds a decimal (ADR 0162, D13)

A `sce-static` machine that holds a `decimal(P, S)` has its model: the decimal is its coefficient, the integer
`value * 10^S`, and each operation the integer one the lanes compute, rounded once by the mode the document names.

## Who it concerns

An author of the properties of a machine that holds a decimal, and a tool that reads a run trace of one. A machine that
holds none is judged as it was.

## What to do

- `sce-codegen model`, `formal document` and `formal properties` take a machine that holds a decimal, where they
  refused it as `formal/no-translation`. Write each decimal an exploration names as its canonical text, as it crosses
  the wire: `<sce:value>{"share": "94.995"}</sce:value>`. A JSON number there, and a text of fewer digits after the
  point than the type has, are `formal/declaration`.
- The condition of a property compares a decimal with a decimal of any scale and with an integer, as the numbers they
  are: `mean <= 100`.
- Read `integer-range` in a verdict as you read it of a `uint64`: TLC holds 32-bit integers, and a step that forms a
  coefficient past them, which one of ten digits or more may, is cut and counted. Apalache reads the same model whole.
- The plan of a view with a viewer may compute with a decimal: a `sce:noninterference` statement of such a view is
  judged, and a page is read from each decimal its rows tell apart.
- `toDecimal`, `toFloat64` and `toFloat32` are refused by name, as every binary real is.
- A run trace of a machine on Rust says the data of an event that holds a decimal, where it said none.
