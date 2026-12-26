# A composed value read through an index is taken whole by no statement, ADR 0086

`sce-codegen check` accepted a `sce-static` statechart that takes a list, or another composed value, whole where it is
read through an index of a list or at a key of a map, and every backend then refused the machine
(`generate/unsupported-feature`). It is now refused where the document is read, once for every backend
(`scxml/static-datamodel-rule`; ADR 0086, section 6, item 1, and ADR 0108, D12 rule 6).

## Who it concerns

A statechart that writes one of these, `rows` a list and `m` a map:

- `<assign location="kept" expr="rows[i].tags"/>` or `expr="m[k].tags"`, where the field holds a list, a union or a
  JSON object of no schema, and `expr="m[k]"` where the map's value is a list;
- `<foreach array="rows[i].tags" ...>`, but not `<foreach array="m[k]" ...>` or `<foreach array="m[k].tags" ...>`, which
  walk what the map holds as before;
- a `<param expr="rows[i].tags"/>`, or a `<content expr="rows[i]"/>` whose record holds a list.

No generated machine changes: none was generated from such a document. A tool that reads the code of the refusal finds
`scxml/static-datamodel-rule` where `generate/unsupported-feature` was, and a list at a key taken into a variable of
another type is that code too, where it was `expression/unsupported-construct`.

## What to do

Take the value from the item of a `<foreach>` over the list that holds it, which is a place that is there:

```xml
<foreach array="rows" item="row" index="at">
  <if cond="at === i"><assign location="kept" expr="row.tags"/></if>
</foreach>
```

A list held at a key of a map is walked where it is held, and a list variable is filled from it:

```xml
<sce:clear target="kept"/>
<foreach array="m[k].tags" item="tag"><sce:append target="kept" expr="tag"/></foreach>
```
