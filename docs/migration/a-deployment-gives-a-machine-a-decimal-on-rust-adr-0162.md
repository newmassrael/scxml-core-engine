# A deployment gives a machine a decimal on Rust, ADR 0162

A `<data sce:from="deployment">` of a `decimal(P, S)`, alone or inside a record, a list or an optional value, is given
in the `config:` of the machine's deploy entry, as its canonical text in quotes: `share: "0.25"` for a
`decimal(3, 2)` (docs/SCE_ACCEPTED_SUBSET.md, section 2.8.4). The build holds the text to the type and writes it into
`<machine>.config.json`, which `<Machine>Deployment::read` reads.

## Who it concerns

A deployment of a Rust machine that declares such a value. Its `config:` was refused as `mesh/deploy-config-invalid`
whatever it wrote, and only a `config_file:` could give the value.

## What to do

Write the value in quotes, with exactly `S` digits after the point and no leading zero. A YAML number (`share: 0.25`)
is refused: it is a binary double by the time the build reads it.
