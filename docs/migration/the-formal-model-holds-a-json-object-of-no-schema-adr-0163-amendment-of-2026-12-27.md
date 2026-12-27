# The formal model holds a JSON object of no schema (ADR 0163, amendment of 2026-12-27)

## Who it concerns

An author of the properties of a `sce-static` machine that holds a `json_object[B, depth D, members K]`, and a tool
that reads the verdicts record `sce-codegen formal properties --record` writes. A machine that holds none is judged as
it was.

## What to do

- `sce-codegen formal document` and `formal properties` take a machine that holds such an object, where they refused it
  as `formal/no-translation`. Write each object an exploration names as the object itself:
  `<sce:value>{"extra": {"due": null}}</sce:value>`. A number past 64 bits in one, and a member given twice, are
  `formal/declaration`.
- `member(v, 'name')` stands in the condition of a property, of a machine and of a deployment, as it does in the
  machine. Of an optional object that is absent it reads absent.
- Read what the judgement says beside its verdicts: for each member `member()` reads, the shapes (absent, `null`, a
  scalar, an object or an array) that no object of your exploration has there. No verdict speaks of an object of such a
  shape. Name one in the exploration to have it judged.
- A record gains the field `unexplored_members` where there is such a shape: a list of `{"member", "of", "missing"}`,
  the shapes spelled `absent`, `null`, `scalar` and `nested`. It is left out where there is none. A reader that refuses
  a field it does not know learns this one.
- A run trace of a machine on Rust says the data of an event that holds such an object, where it said none.
