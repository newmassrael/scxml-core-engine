# A child composed into its parent's model starts (ADR 0214, S20)

The model `sce-codegen formal properties` writes of a machine whose `<invoke>`s start children held the children and
never started one. Every send to a child raised `error.communication`, and nothing came from it. A child now starts as
the macrostep that entered its state ends, as every lane starts it.

## Who it concerns

An author of the properties of a `sce-static` machine that starts a child session, or of a deployment with such a
member. A machine that starts none is judged as it was, and no generated machine changes.

## What to do

- Judge such a machine again: each verdict of it so far was of a machine whose children were never there. A property
  that held for that reason may be found broken, and one found vacuous may hold.
- Expect more states in the search, and more time: the children's steps are in it now.
