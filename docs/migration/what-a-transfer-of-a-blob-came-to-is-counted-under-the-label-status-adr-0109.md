# What a transfer of a blob came to is counted under the label status (ADR 0109)

`sce_server_blob_transfers_total` names its second label `status`, as the other families that count by an answer's
status do. It was `outcome`. The label's values are as they were: each status a transfer is answered, and `cut` and
`corrupt` for one that ended short. A renamed label names a new registry, so the registry is
`sce-metrics-2`; every other family, label and value of `sce-metrics-1` is in it unchanged.

## Who it concerns

- An operator whose dashboard or alert reads `sce_server_blob_transfers_total`, or reads the registry's name from
  `sce_metrics_info`.
- A consumer in Rust that implements `Metrics` and matches `Counter::BlobTransfers`, or makes one.
- A consumer in C++ that compares `SCE::Metrics::kRegistry`; the families of `host/Metrics.h` are as they were.

## What to do

- Write `status` for `outcome` in a query of that family: `sce_server_blob_transfers_total{status="corrupt"}`.
- Write `sce-metrics-2` where a query or a check names the registry.
- Write `Counter::BlobTransfers { transfer, status }` in Rust; `status` is still a `BlobOutcome`.
