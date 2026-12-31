# A viewer of a view may be a principal of one of several kinds (ADR 0194, A2)

A view may name the kinds of principal its viewers are of, `<sce:viewer of="principal" kinds="user license"/>`, each the
`subject_type` of the relation tuples that name one. A viewer is then its kind and its identity, so the license `7` is
never the user `7`. A view of `person` or `instance` is generated as before.

## Who it concerns

An author of a view whose readers are not all persons, a Rust host of a machine that holds one, and a caller of
`sce_forge_runtime::view_maintenance` or of the crate `sce-view-reference`.

## What to do

- Hold a viewer by its kind and its identity: `machine.hold_<view>(&<View>Viewer::of("user", "ann")?)`, where `of` gives
  nothing for a kind the view does not name. `<View>::VIEWER_KINDS` lists the kinds, and
  `<View>::viewer_of_subject(kind, subject)` gives the viewer a principal's subject names.
- `sce-codegen view eval` takes a viewer of such a view as an object, `{"kind": "user", "id": "ann"}`. It reads the
  identity of every viewer in the type of a tuple's `subject_id`, where it read a number alone.
- `Relations::standing` and `viewer_of` of the runtime take who a viewer is (`ViewerOf`) where they took the name of its
  type; a text is one, so a call that gives a name is written as before.
- `sce_view_reference::Plan::viewer` is a `plan::Viewer`, no longer the name of a type.
- A deployment lists such a view `readable:` with the issuer of each kind.
