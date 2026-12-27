# A statechart two of whose states have one id is refused

A `<state>`, `<parallel>`, `<final>` or `<history>` whose `id` an earlier one of the document has is refused as
`validation/duplicate-id`, at the later one, with the earlier one named as a `conflicting-use` site of the record. The
document is read with its includes and its templates expanded, so a file of states included twice in one document is
refused too.

Such a document was generated until now, and the later element took the place of the earlier one: its transitions and
its content were in no machine, and nothing said so.

## Who it concerns

- A consumer with a document that writes one state id twice, or that includes one file of states twice, or uses one
  template of states twice without a parameter in the id.

The states of a child written in-line in an `<invoke>` are the child's own, and may have the ids of the parent's. One
file included by several documents, once in each, is not concerned.

## What to do

- **Give one of the two another id**, and see which of them each `target` and `initial` means: until now every one of
  them led to the later element.
- **Compare what the machine does afterwards.** The earlier element is in it again.
