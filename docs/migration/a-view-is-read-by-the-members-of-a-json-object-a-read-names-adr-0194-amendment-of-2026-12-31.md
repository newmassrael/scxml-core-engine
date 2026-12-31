# A view is read by the members of a JSON object a read names (ADR 0194, amendment of 2026-12-31)

A page of the rows whose `json_object` has every member of a value the read supplies: the labels of a thing, chosen by
whoever put it, where no document can name them.

## Who it concerns

An author of a view read by pages, and a tool that reads the forge AST or runs `sce-codegen view eval`. No document
accepted before is refused or generated otherwise. The Rust lane, the one that prints a view, prints such a view as the
circuit that keeps, beside its rows, a list of them for each member some row has: `view_maintenance::Searched` of the
forge runtime. A statement of noninterference of such a view is judged over every object the members of its rows make.

## What to do

- Declare the parameter as a `json_object` of at most 8 members and no deeper than the column's, and ask by a top-level
  conjunct: `<sce:where cond="contains(e.row.labels, $labels)"/>`. It stands beside lookups and seek bounds, once in a
  view, on a column that is never absent, and before no `<sce:group>`.
- State the most rows a read looks at on the page, `<sce:page type="record:P" after="record:A" examines="looked=1000"/>`,
  and declare the page's record with `rows` and `next` and no `total`.
- Read until `next` is absent. A page may show fewer rows than were asked for, or none, and still have a `next`: the read
  looked at as many rows as it may, and the walk goes on after them.
- A statechart asks by an object a place holds, `events.page(_event.data.labels, null, 20)`, whose bounds are no larger
  than the parameter's; a request of a `readable:` view declares the parameter as a field of the same type.
- Ask by the first level alone. A row has a member by its name and its whole value, however a number or a text is
  spelled; `null` is a value, and not the lack of the member; and `{}` asks for nothing, so every row is shown.
- A tool that reads the AST: the page of a view has `examines`, a bound, where the document states it.
- The sentences of `view/parameter-not-keyed` and `view/parameter-type-mismatch` name the third form of a conjunct; their
  codes and their fields are as they were.
