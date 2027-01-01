# A catalog in a language the compiled data does not hold is refused (ADR 0158)

A message is written by ICU4X's compiled data, at the versions `unicode/pin.toml` names, and that data holds 158
languages. A catalog in any other, and a language a deployment supports that reaches a catalog and is none of them, is
now refused with `validation/message-catalog`, which names the language. Before, its dates were written with a month as
`M01` and its plurals were counted by one category, with no warning.

## Who it concerns

A consumer with a `message-catalog` document in such a language, or one of them under `languages:`: Swiss German
(`gsw`), Malagasy (`mg`) and Manx (`gv`) are among them, as is Punjabi in Arabic script (`pa-PK`), whose data is of
another script. A region of a language the data holds is held, as `de-CH` is.

## What to do

- **Take the language out of `languages.supported`, and its catalog out of the build**, until the data holds it. Lookup
  then shows its readers the next language they prefer.
- `HELD` in `backends/rust/text/src/language.rs` lists the languages there are.
