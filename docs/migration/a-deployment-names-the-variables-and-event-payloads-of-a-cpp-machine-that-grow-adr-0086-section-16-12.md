# A deployment names the variables and event payloads of a C++ machine that grow (ADR 0086, section 16.12)

A generated C++ machine holds each of its texts, byte strings and lists in itself, in the room of the bound its type
states. A deployment can now name single places that grow instead: the machine's entry in the deployment file takes a
`variables:` section keyed by the variable's id and an `events:` section keyed by the event's name, each entry with
`storage: fixed` or `storage: grown`. What a grown place holds is allocated as it is filled, at every depth of it, and is
held to the same bound. A machine whose deployment names no place, or names every one `fixed`, is generated as before.

## Who it concerns

It concerns a C++ host whose machine declares a bound far wider than what it usually holds, such as a list of a thousand
records of which ten are used, and which has no room for the whole bound in the machine. A host that generates for
another language, or that has a use for the room, writes nothing.

## What to do

- **Name the place** in the deployment file, under `topology.<device>.machines.<machine>`, and generate the machine with
  `--deploy`. A place of a child the machine starts is named under the child's own machine, and the run that generates
  the parent with `--children`, or a build that follows its `--plan-children` answer, generates the child so:

  ```yaml
  variables:
    history: { storage: grown }
  events:
    "batch.sent": { storage: grown }
  ```

- **A type you spell** for such a place names the storage that grows: a list is
  `SCE::Forge::OwnedList<T, N, SCE::Forge::Heap>`, and a record or a union it holds that keeps a text, a byte string or a
  list has the suffix `Grown`. A host that reads a published value through a view changes nothing.
- **A name is judged.** One the document has no such place for, and `grown` on a machine of `platform.class: mcu`, end the
  run as `mesh/deploy-storage-invalid`. Either key for a machine generated in a language other than C++, and one for an
  event whose data nothing in the document reads, end it as `generate/unsupported-feature`: remove the key.
- Generate the machine again with the runtime of the same commit.
