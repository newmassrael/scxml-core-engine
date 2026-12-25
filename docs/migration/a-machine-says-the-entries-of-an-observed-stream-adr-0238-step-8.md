# A machine says the entries of an observed stream (ADR 0238, step 8)

## Who it concerns

A deployment one of whose machines is told the changes of another system and says them into an observed stream. For
what no longer compiles: whoever writes a peer table by hand, calls the generator as a library, or runs a machine
without a pool. A document that writes neither attribute generates the machine it did, and its peer table gains one
line, `observes: None,`.

## What to do

- **`streams.<name>.inbound`** names the machine whose document says the stream's entries, and **`sce:origin` and
  `sce:version`** on a `<send type="sce:journal">` make the send say one (docs/SCE_ACCEPTED_SUBSET.md, sections 2.8 and
  2.15). Rust alone serves it, as it alone serves the journal.
- **`sce_rust_mesh::peers::Sessions` has a field `observes`**: a peer table written by hand names it, `None` for a pool
  that says no observation. A generated table does.
- **A library caller** fills `inbound` of `mesh::deploy::StreamConfig` (`None`), `observes` of `mesh::topology::KeyedPool`
  (`None`), and `observed_origin` and `observed_version` of `model::Action` (empty), which `Default` gives.
- **A host that runs a machine without a pool** and takes what it observes (`EngineState::take_observed`) names it the
  stream first, `EngineState::observe_into`. A machine named none is refused each observation it says
  (`error.execution`).
