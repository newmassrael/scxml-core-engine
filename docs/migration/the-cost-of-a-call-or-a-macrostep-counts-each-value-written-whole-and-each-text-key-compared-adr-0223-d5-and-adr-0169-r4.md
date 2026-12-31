# The cost of a call or a macrostep counts each value written whole and each text key compared (ADR 0223, D5, and ADR 0169, R4)

A put, an append, a `return`, a record built from its fields and a `<send>` cost a tick each, whatever the values they
write hold, and a search of a map cost a tick for each entry whatever its keys hold. Each now costs the bytes it copies
or compares, at their bounds, so the cost of a document is a bound of the work it does. No default budget changed:
2^24 ticks for a call and 2^26 for a macrostep.

## Who it concerns

A consumer with a machine or an algorithm that does one of these: its cost is higher, and may be past its budget.

| Where | Ticks, for a value of `c` cells |
|---|---|
| a put of a key and a value, an append, a record's or a union's field | `c` more |
| `<sce:return expr="..."/>`, and a record a call answers | `c` more each |
| a `<param>`, a namelist's variable and a `<content expr="...">` of a `<send>` or a `<donedata>` | `c` more |
| a loop whose body writes the list or the map it walks | `c` of the list or the map, once |
| a lookup `m[k]`, `has(m, k)`, a put and a remove, of `n` entries and a text key of `k` bytes | `1 + n * (1 + k) + k`, from `1 + n` |

A cell is a byte of a text or a number, and a list, a map or a record has those of what it holds. A number alone is
written in its statement's tick, and so is one that is a key: a document that holds numbers alone costs what
it did. The documents to look at first are those that search a map by a text key inside a loop, or that append records
of long texts there: a map of 1024 texts of 256 bytes costs 263425 ticks a lookup, from 1025, so a loop of 256 rounds
that looks one up is past the default budget of a macrostep.

A document that copies a value whose length nothing bounds, `<param name="by" expr="_event.origin"/>` for one, has no
cost at the build any more. It is not judged by the default budget, and one that declares a budget is refused with
`obligation/budget-over-unbounded-cost`.

A deployment that uses one of these standard documents under a budget of its own (`reaction_budget_ticks:`), or an
algorithm that calls one: each declares more, at the numbers it is written with.

| Document | Budget, from | to |
|---|---|---|
| `sce:std/scim/provider.scxml` | 541537255680 | 684832284928 |
| `sce:std/scim/scim_attributes.scxml` | 12288 | 81408 |
| `sce:std/scim/scim_provider_config.scxml`, `scim_resource_types.scxml` | 142336 | 432640 |
| `sce:std/merge/mv_value_drop.scxml` | 65600 | 131136 |
| `sce:std/merge/mv_value_keep.scxml` | 65600 | 131232 |
| `sce:std/shared/register_values.scxml` | 33587232 | 58802208 |
| `sce:std/acl/acl_membership.scxml` | 288436767 | 288437023 |

What a document does and what is generated of it do not change.

## What to do

Where a document is refused with `obligation/cost-over-budget`, the message has the term and its value at the build.
Lower the bound of the text or of the list the term names, look a key up once before the loop and not in each round, or
declare what the work needs: `<sce:budget ticks="..."/>` in the algorithm's signature or on the machine's root, as a
term of the limits the cost reads.

Where a document is refused with `obligation/budget-over-unbounded-cost`, keep the text in a variable of a bounded type
and send that, or take the budget out.
