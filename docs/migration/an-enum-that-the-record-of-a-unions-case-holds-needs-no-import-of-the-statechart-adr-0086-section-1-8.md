# An enum that the record of a union's case holds needs no import of the statechart (ADR 0086, section 1.8)

A statechart that imports an event schema holds every record and enum the schema reaches through its own imports. An enum
was reached through the records a schema holds and not through the cases of a union it holds, so a machine that carried
such a value named the enum by the alias of a document it does not import. The enum is now held as every other one is,
under a name made from its document's, or under the statechart's own alias where it imports the enum.

A test component that imports a CBOR codec as a message type holds the records and enums the codec's entries name in the
same way.

## Who it concerns

A consumer whose statechart imports a schema that holds a union, one of whose cases is a record with an enum field, and
does not import that enum itself. Every backend and the Interpreter.

## What to do

Regenerate. An import of the enum written only to make the machine generate may be removed, and one the statechart's own
text names stays.
