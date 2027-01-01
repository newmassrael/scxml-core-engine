# A deployment names the languages it shows its messages in (ADR 0158)

A `deploy.yaml` may hold `languages:`, with `supported`, a list of language identifiers in their canonical form, and
`default`, one of them. `orchestrate --deploy` then holds the message catalogs it is given to those languages: each
reaches a catalog of every message set the catalogs are of, its own or one of a language it inherits from, and every
message it reaches is right in that language (`validation/message-catalog`, `validation/message-argument`).

## Who it concerns

Who writes message catalogs, and who builds a `DeployConfig` in Rust. A deployment without the key is read as before.

## What to do

A `DeployConfig` written as a struct literal gains `languages: None`. A deployment whose application formats catalogs
names its languages:

```yaml
languages:
  supported: [en, en-GB, ko]
  default: en
```
