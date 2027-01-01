# A machine of a deployment may send to the children it invokes

A `<send>` to `#_<invokeid>`, a session the machine itself invoked, was looked for among the bindings of its deployment and
refused as an unresolved send target. It is delivered to that child, as it is for the same document generated without a
deployment. So is a written `#_scxml_<sessionid>` and the location `sce://scxml/<sessionid>`.

## Who it concerns

- An author whose document was generated alone and refused once a deployment named it.
- Nothing a deployment had accepted before changes.

## What to do

- Nothing. What a document did to avoid the refusal, as a child that asks its parent for each event, may stay.
