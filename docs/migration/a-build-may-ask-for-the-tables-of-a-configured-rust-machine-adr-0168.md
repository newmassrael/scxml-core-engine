# A build may ask for the tables of a configured Rust machine, ADR 0168

`sce-codegen generate --transition-tables`, or `StatechartCodegenOptions::transition_tables`, prints what a Rust
machine with a `<parallel>` or a `<history>` selects and does as tables it walks. Without it the machine is printed as
before.

## Who it concerns

A build that generates such a machine and wants it smaller. Nobody else: the option is off by default, and a machine
with neither element is printed the same with it.

## What to do

Nothing. To try it, generate with the option and measure size and instructions per event on the target: the tables are
the smaller code and run more instructions for each event.
