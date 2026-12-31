# A judgement of seams is split in parts by what each body weighs, ADR 0170

`sce-codegen formal seams --shard k/N` judges the k-th of N parts of the implementations a seams manifest declares, and
an implementation may say what its judgement weighs in that plan, `"weight": <a whole number>`.

## Who it concerns

A repository whose judgement of its bodies takes longer than one job of its CI should. A manifest that names no weight
is judged as before, under the same keys. A program in Rust that builds a `seams::Options` or a
`seams::Implementation` of `sce_build::formal` itself names one field more of each.

## What to do

- Run N jobs, each with `--shard k/N`. Each judges the declaration whole and its own bodies, and every body is in one.
- Give each implementation the seconds its judgement took as `weight`, all of them or none: the plan compares them. A
  weight moves no key of a body and proves none again.
- In Rust, write `shard: None` of `Options` to judge every body.
