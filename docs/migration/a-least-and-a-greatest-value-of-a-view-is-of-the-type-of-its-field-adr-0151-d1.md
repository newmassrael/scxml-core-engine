# A least and a greatest value of a view is of the type of its field, ADR 0151 D1

The value of `<sce:min>` and `<sce:max>` is judged as one the field that holds it takes, as the value of every other
column is. The build read a view that held one in a field of another kind, or a value that may be absent in a field that
is never absent, into a plan, and the unit a lane printed of it did not compile or met a value its field does not hold.

## Who it concerns

The author of a view with a `<sce:min>` or a `<sce:max>` whose field is of another type than its value. Such a document is
now refused where it is read, by the code a `<sce:field>` of that value takes (`expression/type-mismatch` for a value of
another kind).

## What to do

- Give the field the type of the value, or one that holds every value of it: a `float64` for a `float32`.
- Where the value comes from the right side of a left join it may be absent: declare the field `optional<T>`, or write a
  value for its absence, `a.row.name ?? ''`.
