# ADR 0226 — A judgement of a models manifest is addressed by unit: each unit is staged with what it reads and keyed by that, so a lane judges again only the units whose key moved

- Status: Accepted (2026-12-11), at a downstream consumer's request, under the owner's standing rule: the most
  long-term correct structure, textbook in its foundations, cost ignored; decided, not asked.
- Date: 2026-12-11
- Number: 0225 is held by a branch that has not landed; this record takes the next.
- Requested by: a downstream consumer whose models lane judges every unit of its manifest on every push, though most
  pushes change the inputs of a few units.
- Builds on: ADR 0115 (D3, D5, D9), ADR 0120 (D3, the units of a shard), ADR 0146 (D1, D5, D6), ADR 0156 (D9, D17),
  ADR 0169 (D6, the keys of the discharge store), ADR 0220 (imports).
- Scope: `sce-build/src/formal/units.rs` (new), `models.rs` (`check`), `imports.rs` (where each file an import
  brings was read), `verdicts.rs` (`Reads`, now the account of both judges), `discharge.rs` (`KeyInputs::unit`),
  `inductive.rs`, `symbolic.rs`, `houdini.rs` and `discharger.rs` (a run is staged whole, with no list of
  imported modules beside it), the command `formal models` (`--list`, `--unit`), the schema
  `schemas/sce-formal-unit-list.v1.schema.json` and its row in `SCE_WIRE_CONTRACTS.md`.

## Context

`formal models` judged a manifest whole, or a part of its units (`--shard`, `--only`). Every run was staged with every
module beside the manifest and every module its imports brought, so what a run read was the directory, not what the
run needed: a consumer could not tell which units a change touched, and a lane that wanted to judge only those had
to compute a closure of the modules itself, which would drift from the judge's.

The properties judge already keys each obligation by what its runs read (`verdicts::Reads`, with the judge's digest,
ADR 0115 D15 and ADR 0169 D6). The models judge had no such account.

## Decision

### D1. A unit is the thing judged, and the declaration is a unit

The units are the ones `--shard` already plans: each run of TLC (with the runs of its promise, its property alone
and what must stay possible), each inductive run, each Houdini entry, each symbolic run, each by the name the report
gives it, `<module>/<unit>`. The checks of the whole manifest, its declaration (`declared`) and that each import is
what it records (`unchanged`), read every file beside the manifest and every file the imports read, and a change to any
of them can change their verdict. They are one more unit, the declaration, named `<manifest file name>/declaration`,
which every judgement judges before any other unit. A change to a file no unit reads moves the declaration's key
alone; it does not move every unit's.

### D2. One account of what a unit reads, used to stage and to key

`units::Sources::reads` is the account: the modules the unit's modules read by `EXTENDS` and `INSTANCE`
(`tla_lex::closure`), among the modules beside the manifest and those its imports bring, but the modules the judge
carries into every run, and the unit's configurations. Before the judge judges a unit it writes exactly that into a
directory of its own (`UnitReads::stage`) and judges the unit over that directory alone; the existing runners stage
from it as they staged from the manifest's directory. A run therefore cannot read a file its key leaves out, and the
list cannot drift from the judgement: both are the same function. TLC is given Apalache's standard modules where a
module a unit taken reads extends one, as the properties judge decides it (`Reads::of`).

### D3. The key

`--list` judges nothing, admits no tool, and prints one JSON line per unit: `unit`, `kind`, `weight`,
`inputs` (each file read, by the path it was read at and its sha256), `key`, `scheme` and `generator`. The key is
the discharge store's tagged digest (`KeyInputs::unit`) of the scheme word, the unit's kind and name, the judge's
digest (`verdicts::tool_digest`: the pinned TLC, Java runtime and Apalache, the generator's sources, the semantics
modules), the unit's entry in the manifest (its model's object, or the whole manifest for the declaration, in the
canonical JSON of ADR 0220) and each input by its staged name and sha256. The path is no part of the key, so two
checkouts of one tree list one key. The whole model entry is taken, not the run's alone, because a run's judgement
reads the model's promise, its symbolic runs and its parts.

The definition lives in `schemas/sce-formal-unit-list.v1.schema.json` and is named by the word `scheme` holds,
`sce-formal-unit-key.1` (`UNIT_KEY_SCHEME`). A change to the definition is a new word, so a consumer never compares
keys of two definitions. Any change to the generator's sources moves every key, since the judge's digest holds them:
the key says only "judged by this judge over these bytes", and a judge that changed is another judge.

### D4. `--unit`

`--unit <module>/<unit>`, given once per unit, judges the declaration and the named units and no other, and prints
the lines it prints now. A name no unit of the judgement has is a problem of the declaration
(`formal/declaration`), so a lane that asks for a unit gone from the manifest is told. The declaration named alone
judges no other unit and admits no tool. `--unit` takes no `--shard` or `--only`; `--list` takes neither, nor
`--unit` or `--record`; `--units parse` takes neither.

### D5. The list is `--list`, not `--plan`

The generator already has a global `--plan`, which docs/adr/0097 builds on, with the flags `--plan-children`,
`--plan-machines` and `--plan-requires` beside it. It runs a generation in memory, writes nothing, and answers
the files the same run would write, so that a build can declare a step's outputs before it runs; its exit status is
the run's own, and it applies only to `generate`, `orchestrate` and `generate-conformance`, refusing every other
command. The list of a judgement's units is not that answer: a judgement writes no file a build compiles, and the
list says what the judge reads, unit by unit, with a key over those reads, so a lane can decide what to judge again. Its
nearest kin is the global `--reads`, which records the files a generation read, and the `--list` of
`formal seams` and of `generate-w3c`, each of which names what the command would judge or generate and does
nothing. Joining `formal models` to `--plan` would give one flag two answers of different kinds, the outputs of a
step and the inputs of a judgement, and would bend `--plan`'s rule that a plan is the run done in memory: a
judgement cannot be run without its tools. So the list is `--list`, as the other formal command that lists what it
would judge spells it, its schema is `schemas/sce-formal-unit-list.v1.schema.json`, and `formal models --plan`
stays refused by the global rule, which names the commands a plan is of.

## Consequences

- A consumer runs `--list`, compares each key with the one it kept a verdict under, and judges with `--unit` the
  units whose key moved; the declaration's key moves with any file beside the manifest or read by an import.
- Each run now reads only what it needs. A model that read a module it did not name by `EXTENDS` or `INSTANCE`
  (no such model is known) is refused by SANY where it was taken before; that is the account working.
- The Apalache library is given TLC only where a unit taken reads it, no longer for every unit of a manifest one of
  whose modules extends it.
- `--units parse` keeps its account: every module beside the manifest and every module the imports bring.

## Not decided here

- Where a consumer keeps its verdicts by key; this record fixes the key, not the store.
