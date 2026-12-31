# A statechart reads a page of a view it holds (ADR 0194, D6)

A statement of a `sce-static` statechart takes a page of a view it holds whole:
`<assign location="page" expr="events.page(_event.data.resource, _event.data.after, _event.data.limit)"/>`. Before, only a
host read one.

## Who it concerns

- The author of a statechart that holds a view with a `<sce:page>` and no viewer.
- A tool that reads the codes of refusals: a statechart that reads a view without one value, whose viewer or whose
  parameters make it many, was refused as `generate/unsupported-feature` and is refused as `view/read-mismatch`, where
  the read is written and not at the variable.

## What to do

- Declare a variable of the record the view's `<sce:page>` names, and assign the call to it: the values of the
  parameters in the order the view declares them, then the seek key the page is read after (`null`, or a place that
  holds the `after` record, `page.next` among them) and the most rows.
- A text or a byte string an argument computes past its parameter's bound writes nothing, raises `error.execution` and
  ends its block, as an assignment to a variable of the parameter's type does.
- Rust alone generates the statement, as it alone holds a view. The formal model refuses it by name.
