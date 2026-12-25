# A machine speaks its own protocol over HTTP (ADR 0238, step 8)

## Who it concerns

A deployment a machine of which is asked over HTTP by a system that is not SCE's. For a name more in what they match on
or call: a program that opens its links itself, uses the limiters of the edge or reads the metrics' enums, and whoever
calls the generator as a library. A deployment that names no such binding generates as before.

## What to do

- **`transport: http_api` on a binding** gives a client that is not SCE's a machine to ask, by the records
  `sce:std/http/http_request.scxml` and `sce:std/http/http_answer.scxml` (SCE_MESH.md section 23). The machine is a
  keyed pool, and Rust alone serves it. The machine a stream names its `inbound` has one, over which the other system
  tells its changes.
- **`sce_rust_mesh::peers::PeerLink` has a variant `HttpApi`**: a host that opens its links by a `match` with no
  catch-all arm names it, and opens none for it. No other binding generates one.
- **A library caller** that matches on `mesh::topology::TransportState`, `mesh::error::OneWayBinding`,
  `mesh::error::DeployError` or `forge::diagnostic::DiagnosticCode` finds a new variant in each: `HttpApi`, `HttpApi`,
  `InvalidHttpApiBinding` and `MeshDeployInvalidHttpApiBinding`. `MeshCodegenInputs` has a field `http_request`, the
  bounds `mesh::http_api::check_document` reads, `None` for a machine without the binding.
