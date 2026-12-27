# A relation tuple may name everyone (ADR 0194, A3)

A document of relations may say, by `<sce:direct everyone="true"/>`, that a tuple of a relation may name every principal
there is. A row such a relation makes readable is then read by each viewer, with no tuple of its own.

## Who it concerns

An author of a `view` document of relations some of whose objects are open to every reader. Documents that do not write
the attribute mean what they meant; the generated circuit of a view with a viewer changes its text and not its answers.

## What to do

- Write `everyone="true"` on the `<sce:direct>` of each relation that may be open to everyone, and give the tuple
  `object_type:object_id#relation@everyone`: `subject_type` is `everyone`, `subject_id` the zero or the empty value of its
  type, `subject_relation` empty. Such a tuple of any other relation derives nothing, as before.
- Read such a relation, and every relation that reads it, as a member of a union: under `<sce:all>`, and on either side of
  `<sce:but-not>`, it is refused as `generate/unsupported-feature`.
- Name no object type `everyone`: a relation of its objects is refused.
- Expect a view read by pages with no group and no left join to keep the rows of everyone, and those of a table declared
  `public="true"`, once however many viewers are held; every other view keeps them for each viewer held, from the
  operator its plan names. The first is refused as a table of another view: read its tables.
- Rust is the lane. The formal model refuses a machine whose view reads such a relation, by the relation's name.
- A host that builds `vm::RewriteTerm::Direct` by hand gives it `everyone`, `false` for what it meant before.
