# A generated C++ machine is replayed by a library of SCE's headers (ADR 0254)

SCE's headers replay an engine-neutral replay scenario against a generated C++ machine: `scenario/Replay.h` drives
the machine, and `scenario/Format.h` reads a scenario as the product does, with the same members, rules and codes. The
files that run on `sce-rust-scenarios` run unedited; `open` and the scenarios of the standard host features are
refused by name.

## Who it concerns

A consumer that runs replay scenarios against generated C++ machines, or reads them in C++. Nothing it compiles today
changes.

## What to do

Nothing is required. To replay, include a machine's `<stem>_sm.h` and `<stem>_sm_saved.h` and then
`scenario/Replay.h`, from an install tree or the Bazel repository, and give `::SCE::Scenario::replay<Machine>` the
scenario's text. A machine whose host takes part takes a host object of yours; the members it may have are listed at the
top of the header.
