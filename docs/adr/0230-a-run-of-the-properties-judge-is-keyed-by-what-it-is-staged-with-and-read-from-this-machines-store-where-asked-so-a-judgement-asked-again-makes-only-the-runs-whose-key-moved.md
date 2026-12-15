# ADR 0230 — A run of the properties judge is keyed by what it is staged with and read from this machine's store where asked, so a judgement asked again makes only the runs whose key moved

- Status: Accepted (2026-12-15), under the owner's standing rule: the most long-term correct structure, textbook in
  its foundations, cost ignored; decided, not asked.
- Date: 2026-12-15
- Number: 0229 is held by a branch that has not landed; this record takes the next.
- Builds on: ADR 0115 (D15, the searches of a judgement of properties), ADR 0169 (D6, the keys and the namespaces of
  the discharge store), ADR 0214 (D8, D9, the judgement of a deployment), ADR 0226 (units, `--list`, `--unit`).
- Scope: `sce-build/src/formal/run_store.rs` (new), `discharge.rs` (the discharger `tlc`, the verdict
  `answered`), `mod.rs` and `tlc.rs` (one account of the files a run is staged with), `models.rs` (a graph run
  read from the store), `properties.rs` (where each definition is, and the text a run reads), `verdicts.rs`,
  `verdicts/composition.rs`, `verdicts/deployment.rs` (each run through the store), `progress.rs` (a run read is
  numbered and named as a run made), `units.rs` (the units of a judgement of properties), the command
  `formal properties` (`--stored`, `--list`, `--unit`), the schemas
  `schemas/sce-discharge-record.v1.schema.json` and `schemas/sce-formal-unit-list.v1.schema.json` and their rows in
  `SCE_WIRE_CONTRACTS.md`.

## Context

`sce-codegen formal properties` made every run of TLC again on every invocation: the graph of the states, a run per
temporal property, the runs of each part made stronger, of each witness and of each capacity passed. Most edits to
a properties document touch one guarantee, and every other run's answer is the one it gave the last time. ADR 0169
D6 keys a prover's discharge by every input it is a function of and keeps it in this machine's namespace of the
discharge store; ADR 0226 keys a unit of a models manifest by what it reads. The properties judge had neither.

## Decision

### D1. One store: the discharge store, under the discharger `tlc`

A run is kept as a record of the discharge store (`schemas/sce-discharge-record.v1.schema.json`), in this machine's
namespace (`$SCE_DISCHARGE_CACHE`, else `~/.cache/sce-formal/discharge`), under a fifth discharger, `tlc`, whose
records say `answered` where a prover's say `discharged`. There is no second cache: the store's framing of a key,
its atomic write, its refusal of a record of another version, key or discharger, and its namespaces are the ones
ADR 0169 D6 fixed. The record's result holds TLC's exit status, what it printed and what the judge read of the graph
it wrote (`definitions/tlc_result`); the output's sha256 is checked on read.

### D2. The key is everything a run's answer is a function of

The key of a run is the store's key (`KeyInputs::of(Discharger::Tlc)`: the bytes `sce-discharge-key`, a zero byte,
`v1`, a zero byte, then the field `discharger` = `tlc`), and after it, in this order, each a field of its name and
its value:

1. `scheme` = `sce-formal-run-key.1` (`RUN_KEY_SCHEME`): a new definition is a new word;
2. `judge` = the judge's digest (`verdicts::tool_digest`): the pinned TLC by everything its jar is built from, the
   Java runtime, the Apalache whose modules TLC is given, the sources of this generator (which hold the classes TLC
   is given, every option the judge passes it, `-fp`, `-seed` and `-lncheck` among them, and every reader of its
   output), and the modules of the semantics;
3. `library` = `apalache` where TLC is given Apalache's standard modules, else `none`;
4. `module` = the module the run checks;
5. `config` = the name of its configuration;
6. `graph` = the graph TLC is asked to write: `unasked`, `whole`, or `labelled` and the variables it labels;
7. `reading` = how the judge reads the answer: `answer` for the answer alone, `labelled` and what each predicate is
   asked (`Over`) for a graph that decides the checks of the states;
8. for each file the run is staged with, by its name in byte order, `file <name>` = the sha256 of its bytes: the
   `.tla` files of the judgement's staging directory, the semantics modules the judge carries for TLC, and the files
   written beside them for this run, each over a file of the same name, the configuration among them. This is
   `tlc::Run::staged_files`, the one account `tlc::run_reading` stages the run by, so no run reads a file its key
   leaves out.

The processors and the memory a run is given are no part of the key: neither moves what TLC answers where it
answers, and a run that ran out of memory answered nothing (D4). A generator that carries no digest of its sources
(`unavailable`) is refused the store: its judge's digest could not tell it from another such generator.

### D3. A run is staged with the definitions it reads

The properties module states one definition per guarantee and per part of one (the guarantee, its witness, the
condition it is asked from, each part made stronger), and knows where each is in its text. A run is staged with the
module as it reads it (`PropertiesModule::text_read_by`): the text around the definitions, and each definition that
the configuration, another module staged, that text, or a definition kept names, and no other. A definition no text
of the run names is no part of what TLC evaluates, so the run answers alike without it; and since a run is keyed by
what it is staged with, a guarantee written otherwise moves the key of each run that reads it, and of no other. A
module whose text was written over since its definitions were placed is staged whole. The run is staged so whether or
not a store is asked for, so the judgement a gate makes is the one a store keeps.

### D4. What is kept is an answer that is a function of its key

Kept: a run that holds (status 0), and a behaviour that breaks a safety or a liveness property (12, 13) found with
one worker; and of a graph, only one read whole. Never kept: any other status (a refusal of SANY, an error of TLC), a
run that could not be made or ran out of memory, a graph not read whole, and a violation found with more than one
worker. TLC with fixed fingerprints and seed searches one order with one worker, so the behaviour and the property it
names are fixed by the key; with several workers the threads choose which behaviour is found first, and which
property of those checked is named, so such a violation is made again. A run that holds is a function of the key
however many workers searched.

Every verdict is kept, not only a passing one, because the pass or fail of a run is the judgement's to say, not the
run's: a part made stronger, a witness of a possibility and an alteration of coverage are asked so that TLC breaks
them. A prover's refutation is not kept (ADR 0169 D6) because a prover that fails has not refuted; a model checker's
violation, with its behaviour, is a refutation.

### D5. The store is read only where it is asked for

`formal properties --stored` reads and writes the store; without it every run is made and nothing is written. No
gate, no landing judge and no lane passes it, so none reads this machine's memory of its own runs as evidence,
exactly as ADR 0169 D6 keeps the developer namespace from the integrator's. `--stored` takes no `--recorded` or
`--parse`, which make no run.

### D6. The units of a judgement of properties: `--list` and `--unit`

`formal properties --list` judges nothing and admits no tool; it prints a line of
`schemas/sce-formal-unit-list.v1.schema.json` per unit, by ADR 0226's account (`units::line_of`, one writer of a line
and of a key): the declaration of the documents (`<properties file>/declaration`, reading each document); the
machine's own unit (`<module>/machine`: the bounds its search reaches, every macrostep ending, settling again, each
capacity declared); and each guarantee and invariant of the machine's own state (`<module>/<sce:req>`). A unit of the
machine or of a guarantee reads each module its runs are staged with, the properties module as D3 stages it for
those runs, and the configuration of each run it plans. `--unit` judges the units it names and the declaration; the
machine's own unit is judged with any other, since every verdict is said within the bounds its search reaches; the
declaration alone writes the module and judges nothing. A name of no unit is refused as `formal/declaration`.
`--list` takes no `--unit`, `--record`, `--recorded`, `--scenarios`, `--coverage`, `--parse` or `--stored`;
`--unit` takes no `--record`, `--recorded` or `--parse`; both are of the judgement of one machine, and are refused by
name for a deployment, as its record is.

### D7. The report says of each run whether it was judged or read

With `--stored`, after the verdicts each run is said on its own line, in the order of its number:
`TLC run <n> (<steps>): module <M>, configuration <C>: judged`, or `...: read from the store under <key>`. A run read
is numbered from the same count as a run made, and named with the steps of its thread, so a read and the run it stands
for are named alike; its line of progress on stderr says the same as it is read.

### D8. A deployment composes each member's runs by that member's keys

A deployment judged by composition judges each member alone (ADR 0214, D9); each member's runs are keyed by what that
member's judgement stages, under the step `member <i> of <n>, <name>`, so a member whose documents did not move is
judged of the answers its runs gave before, and only the runs of a member that moved are made. The runs of the module
of the discharges and of a product are keyed by everything they are staged with, every member's modules among them.

## Consequences

- A judgement asked again with `--stored` and nothing changed makes no run; with one guarantee written otherwise, it
  makes the runs that read that guarantee; with the exploration's bound moved, which every run reads, it makes every
  run.
- Any change to the generator's sources or to a pin moves every key, since the judge's digest holds them.
- A run is staged with fewer definitions than the module states; a definition a run needs and does not name by its
  operator would be refused by SANY, which no gate has seen.
- A violation found with several workers is made again each time; `--workers 1` keeps it.

## Not decided here

- The integrator's signed namespace (ADR 0169 D6) is not built; a lane that keeps verdicts by unit key does so by ADR
  0226's list, not by this store.
