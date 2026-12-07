# ADR 0201 — A gated arm's fields may name a build feature, and a build without it refuses a frame that selects the arm

- Status: Accepted (2026-12-07), under the owner's standing rule: the most long-term correct, textbook structure,
  cost ignored.
- Requested by: a downstream consumer, 2026-12-07, whose ZBuf body carries a shared memory arm that a build without
  shared memory never reads (SR15).
- Amends: ADR 0072 (a variant arm may name a build feature), which this extends from the arms of a variant to the
  arms of a gate.
- Related: ADR 0057 §9 and §10 (one source for every build, merged from each build's own and checked against it),
  ADR 0058 §1 (a length stated while its content is absent), ADR 0065 §6 R4a and R4b (the fields one gate decides are
  one group, and an input the value says).

## Context

ADR 0072 lets a build leave out an arm of a `<sce:variant>`. A codec has a second kind of arm: the fields one
`sce:present-if` test holds set beside the fields its negation holds, which ADR 0065 §6 R4b makes one group, an enum
of two arms the value holds one of. The consumer's ZBuf body (`tests/forge/resources/codec_zenoh_value_zbuf.scxml`)
is such a group: handed `after_shm` clear, its value is a length and that many bytes; handed it set, an encoding and a
list of slices, whose codec, list walk, bounds and storage a build without shared memory compiles and never runs.

## Decision

### 1. The surface

`feature="<name>"`, the attribute and grammar of `<sce:arm feature>` (`[a-z][a-z0-9-]*`), unqualified on
`<sce:field>`, `<sce:repeat>` and `<sce:embed>`. No second spelling: the one name a build feature has in a document
is `feature`. The model carries it on the field (`CodecField::feature`), the forge AST serializes it where it is
set, and the pseudocode renders it as a `feature <name>` line.

### 2. The one shape it takes

A codec's fields that name a feature are the arm one positive test of a flag holds set. Each other shape is refused
by name as `codec/group-feature-shape`, naming the field and the rule it breaks:

- every field that names it is gated by `sce:present-if`, by the same positive test of a carrier's one-bit flag or
  of a flag input: a negated, or-ed or chain-entry gate names no single arm a build can leave out;
- every field that test gates names the feature, and the codec names one feature;
- the test's negation gates at least one field, the arm every build keeps, so the group is a choice in every build;
- the codec's variant arms name no feature (the two at once would be two dimensions of builds the generation does not
  merge), and its variant is not chosen by a field of the arm;
- no field every build holds reads a field of the arm (a length, a count, a flags carrier, a chain), or measures one.

### 3. Two builds, merged

The generator prints the codec twice: once as the document is, and once as the model of the build without the
feature (`CodecModel::without_feature`), which holds none of the arm's fields and records the arm's gate as an arm it
does not hold (`CodecModel::unbuilt`). Every analysis then runs on that model as it runs on any:

- the gate keeps its group, an enum with the one arm the build holds and the same name it has in the other build, so
  the feature is additive: a consumer's code that names the arm every build keeps compiles in both;
- content absent only where the value would hold the arm left out is there in every value the build holds, so a
  length stated while its content is absent (ADR 0058 §1) is derived from its content in that build;
- the input the gate is (`input_<flag>`, ADR 0065 §6 R4a) says the flag clear: no value the build holds says it set.
  So does the input a chain hands an entry from the entry before (`<sce:entry-flag-bind>`) or a parent binds
  (`<sce:flag-bind>`): a chain's law that requires an entry handed the flag set refuses it in that build, as the
  decode would refuse the frame;
- the decode that reaches the arm's gate set records `CodecError::VariantArmNotBuilt`, the refusal of ADR 0072, and
  does not read the frame as the other arm.

The two Rust texts are merged as ADR 0057 §9 merges the variants of a product line, every part they write alike
written once and every other under `#[cfg(feature = "<name>")]` or its negation: the arm's variant, the generics,
bounds, aliases and imports its fields bring, its accessors, its read, its write and its size. The merged text,
resolved for each build, is checked to be the text that build printed (ADR 0057 §10). A merge that fails either is a
generator defect, refused by name and never written. ADR 0072 places each `#[cfg]` of a variant's arm by hand; the
arm of a gate reaches every part of the codec its group reaches, so its `#[cfg]` are placed by the merge, the one
path a product line's features already take, and no third path is written.

### 4. The backends

- Rust compiles the arm where the feature is on. The crate that compiles the codec declares the feature, on by
  default, so a build that names no feature keeps every arm.
- C11, C++, Go, Kotlin, Python and Swift refuse such a codec by name until each compiles an arm out of a build
  (`codec_construct_refusal`, which the conformance schedule reads too), and so does every codec or document that
  holds one.

## Consequences

- A build without the feature compiles none of the arm, and in the consumer's ZBuf body none of the slice codec.
- A frame handed the gate set is a refused frame in that build, never a misread one.
- A codec with a gated arm states no inline test vector, as no codec with a gated field does.
- The AST and XSD gain an optional attribute, additively; both surfaces are pre-release. The diagnostic contract gains
  one code.
- Considered and refused: placing each `#[cfg]` by hand at every site a group reaches (its type, the storage trait's
  bounds, the owned and view aliases, each form's accessor, the eager and view decodes, the write and the size), a
  second set of sites beside the ones ADR 0065 prints the group at, each a place to miss the `#[cfg]`; the merge
  derives them from the two prints and the check refuses a miss.
