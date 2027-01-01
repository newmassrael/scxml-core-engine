# A Rust build writes the messages of its catalogs in the languages of its deployment (ADR 0158)

`sce-codegen orchestrate --deploy` of a set that holds `message-catalog` documents, under a deployment with a
`languages:` block, now writes Rust: `languages.rs`, the type `Language` of the languages the deployment supports, and
for each message set `<message set>_text.rs`, the text of each of its cases in each of them. A message set is written from
all its catalogs together, so no file is of one catalog.

Before, the same build was refused by name.

## Who it concerns

- A consumer that keeps message catalogs and builds for Rust.
- A consumer whose catalog takes an argument of an enum with `sce:strict-variants="false"`: a message no longer selects
  by it, and is refused with `validation/message-argument`, since a number no variant names has no name to choose by.

Nobody else: every other backend refuses a catalog by name, as before.

## What to do

- State the languages of the application in the deployment, and a default among them:

  ```yaml
  languages:
    supported: [en, en-AU, pt-BR]
    default: en
  ```

  A catalog generated without them is refused with `generate/invalid-config`.
- Turn on the feature `message-text` of `sce-forge-runtime`, and declare the units beside the union or the enum of each
  message set, as every generated file is declared.
- Choose the language once, by what the person prefers, and write every message in it:

  ```rust
  use sce_forge_runtime::message_text::Presentation;

  let shown = Presentation::<Language, _>::preferred(&["en-NZ", "pt"], |utc_seconds| offset_of_the_zone_at(utc_seconds));
  let sentence = shown.text(&message)?;
  ```

- Close the enum a message selects by, or carry a closed one beside it.
