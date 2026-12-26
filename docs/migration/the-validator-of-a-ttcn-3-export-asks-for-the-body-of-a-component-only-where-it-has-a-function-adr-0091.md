# The validator of a TTCN-3 export asks for the body of a component only where it has a function (ADR 0091)

A component that invokes PTCs has a function for each configuration that holds it. One that a document imports and that
no configuration holds has none, and the export SCE writes gives it its component type alone. The validator reported
each state, transition and `<invoke>` of such a component as `construct-missing`.

## Who it concerns

Who runs `sce-ttcn3-validate`, or `sce_ttcn3_validator::validate`, over the export of a suite one of whose documents
imports such a component. No other export is judged differently.

## What to do

Nothing. The export SCE writes of such a suite passes. A change that was made to a suite for this finding alone, the
import taken out, may be taken back.
