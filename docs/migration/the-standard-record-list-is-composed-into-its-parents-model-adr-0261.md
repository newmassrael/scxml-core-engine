# The standard record list is composed into its parent's model (ADR 0261)

`sce-codegen formal properties` takes a machine that invokes a document of the standard library by its name, the
shared record list (`sce:std/shared/record_list.scxml`) among them, and holds it as a copy, as it holds a child named
by a file. A child that sends to a peer (`#<name>`) is held too where the machine is judged alone. A record `<data>`
assigned whole from an element of a list (`<assign location="op" expr="taking[took]"/>`) has a model, in any
document.

## Who it concerns

An author of the properties of a `sce-static` machine that invokes the shared list, or a child that sends to a peer.
No generated machine changes.

## What to do

- Each was refused as `formal/no-translation` and is judged now.
- Read the bounds of the verdict. Where a child sends to a peer, a peer may send it any event it takes, and the
  exploration gives it none: the verdict names them, "the events the child `list` takes that nothing gives it". A
  property that must hold whatever the other copies of the list do is not shown by it.
- In a deployment such a child stays refused by name.
