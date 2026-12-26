# A dispatch inside the tag is refused for a body that reads its own (ADR 0100, amendment of 2026-12-26)

## Who it concerns

It concerns a codec whose `<sce:arm>` or `<sce:default>` dispatches its body on a flag inside the variant's own tag,
where that body names a tag of its own. No codec of the repository is one.

## What to do

- **`sce-codegen` refuses, for every language, a `<sce:variant-dispatch>` on a flag inside the variant's own tag whose
  import is the body of an `<sce:arm>` or of the `<sce:default>` and has `tag=` on its `<sce:variant>`**
  (`validation/attribute-rule-violated`, at the dispatch). The code generated for one read the frames of the arm wrong:
  the body's tag was read as the first bytes of the body's arm. At the default arm a frame could hold two tags that
  disagree, which some languages held and others threw on.
- **Dispatch the import on a flag outside the tag**, or **drop the dispatch**, so that the body reads its arm by its own
  tag alone: the frame keeps its bytes. A flag leaves the tag where `tag-except` names it, and the `value` of each arm
  then has none of its bits. Or **drop the body's `tag=` and the field it names**, so that the flag is the body's tag:
  the frame loses the body's own.
- **Swift refuses what the other languages refuse of a `<sce:variant-dispatch>`, by the same codes**: a flag that is not
  declared, that has a `value`, that has too few values for the arms, that names no arm of the body, or whose carrier
  comes after the embed; and an embedded variant with neither a dispatch nor a `default="true"` arm
  (`codec/variant-dispatch-*`). It asked none of these: it refused a dispatch it does not print, by that alone, and
  generated the rest. Such a document generated for no other language.
