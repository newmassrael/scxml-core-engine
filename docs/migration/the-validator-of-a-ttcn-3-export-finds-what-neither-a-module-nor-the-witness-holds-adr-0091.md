# The validator of a TTCN-3 export finds what neither a module nor the witness holds (ADR 0091)

A definition left out of a module and of `S.witness.json` alike was no violation while its construct had an entry of its
rule: an integer type of the types module, a codec function, the reference to a PTC, the function of one configuration.

## Who it concerns

Who runs `sce-ttcn3-validate`, or `sce_ttcn3_validator::validate`, over an export, and reads the codes it prints. The
export SCE writes of a suite has no more violations than it had: a finding is of an export written or edited apart from
it, or of a defect of the exporter.

## What to do

- `location-missing` is a new code: an entry of the witness does not name a place its rule writes for its construct, by
  the suite's documents. The export owes the definition, and the witness its place.
- An import of a consumer's module the behaviour module leaves out was a `form`. It is `location-dangling` where the E16
  entry names it, as it was beside the `form`, and `location-missing` where the entry does not.
- A `receive` that stores its message in a local its function does not declare is a `form`.
- `Violation` has the variant `LocationMissing`, which an exhaustive match gains an arm for.
