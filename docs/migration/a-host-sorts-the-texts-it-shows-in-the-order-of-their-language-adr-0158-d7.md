# A host sorts the texts it shows in the order of their language (ADR 0158 D7)

The formatter of `sce-forge-runtime`'s feature `message-text` gains the type `Collator`: CLDR's order of texts for one
language, at the version `unicode/pin.toml` names, on native targets and `wasm32-unknown-unknown`. Nothing is taken away
and no generated code calls it.

## Who it concerns

- A Rust host that shows a list of texts to a person, sorted by a name or a title.
- A consumer that vendors or audits what a build of `message-text` takes from crates.io: five packages join it,
  `icu_collator` 2.2.1, `icu_collator_data` 2.2.0, `utf16_iter` 1.1.0, `utf_types` 1.0.0 and `write16` 1.0.0.

Nobody else: a machine orders texts by their bytes, as before.

## What to do

- Sort a list where it is shown, by the order of the language the messages are in:

  ```rust
  let order = shown.collator();
  names.sort_by(|a, b| order.compare(a, b));
  ```

  `Collator::with_punctuation_last` takes a language's tag and lets spaces and punctuation tell texts apart only where
  nothing else does.
- Keep no order it gives, and hand a machine none: it moves with the version of the data.
