# The budgets of the standard algorithms move with their limits, ADR 0169

Twelve standard algorithms whose work grows with a limit were held to a budget that did not: the default of a call, or
a number. A build that raised the limit far enough was refused (`obligation/cost-over-budget`) with advice only the
author of the document can take. Each of them declares its budget as a term of the limits it reads now.

## Who it concerns

A build that moves `merge_digest`, `merge_values`, `merge_entries`, `shared_roster`, `scim_name`, `json_name` or
`json_text`, and a repository that commits what is generated from `merkle_diff`, `merkle_insert`, `merkle_prune`,
`mv_value_drop`, `mv_value_holds`, `mv_value_keep`, `orset_contains`, `orset_observed`, `record_roster`,
`scim_attributes`, `scim_provider_config` or `scim_resource_types`.

## What to do

Nothing for a build: what was accepted is accepted, and what each algorithm answers is unchanged. Generate a committed
tree anew: its `source-hash` and its `SCE-MAP` lines move.
