# A map hands the system adapter values (ADR 0247, D12)

## Who it concerns

It concerns who adds a `<sce:map-parameter>` to a `test-port-type`, and a
program that takes the codes of SCE's diagnostics as a closed list, reads the `--emit-ast` output of the test profile,
or builds a `TestPortTypeModel` or a `TestMap` of `sce_build` itself. Every document accepted before is accepted as
before and generates the same units.

## What to do

- A `test-port-type` may declare `<sce:map-parameter id type>`, and each `<sce:map>` onto a system port of that type
  then gives each of them in a child `<sce:map-param name>` with a `value` or a `module-parameter`. A port type that
  gains one refuses every configuration that maps a port of it and does not give it (`test-profile/map-parameter`, a
  code of its own, so a reader of the diagnostics with a closed list of codes gains one).
- No backend generates one yet: a configuration whose map gives a parameter is refused by name
  (`generate/unsupported-feature`). The TTCN-3 export writes the `map param` list of the port type and the `param` of
  each `map`, and refuses a map parameter that has the name of a module parameter of the suite
  (`test-profile/export-name`), since TTCN-3 holds the two in one branch of its scopes. In a configuration where a map
  of a PTC gives one, the functions that create PTCs have a `system` clause.
- In the `--emit-ast` output a port type has the member `map_parameters` and a map the member `params` only where the
  document writes them. A library caller of `sce_build` that builds a `TestPortTypeModel` or a `TestMap` itself gives
  the new fields.
