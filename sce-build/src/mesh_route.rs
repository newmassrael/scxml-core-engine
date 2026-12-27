// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! By which of two routes a backend serves a `<invoke type="sce:mesh-rpc">`: the
//! router its templates generate, or the host's.

use crate::language::Language;

// ── Mesh-rpc: who serves it ──────────────────────────────────────
//
// SCE_MESH.md §9.5 `<invoke type="sce:mesh-rpc">` is served on every
// backend, by one of two routes, so the former
// `reject_mesh_rpc_in_unsupported_lang` fail-fast gate is retired — no
// backend can reach its templates with a Mesh request it drops.
//
// - A backend whose embedded tree carries `templates/mesh/<lang>/` (C++)
//   generates its own `TransportRouter`, and its templates lower the
//   invoke into that router's `performMeshInvoke`.
// - Every other backend lowers it to a host-served invoke of the same
//   type (`host_processor_analyzer::lower_mesh`), which the host's Mesh
//   router runs through the runtime's dedicated mesh-rpc door — the
//   route §mesh-19 already gave `<send target="#peer">`.
//
// The gate had been kept, not retired the way `<sce:action>`'s was
// in `crate::generator`, because ARCHITECTURE.md Principle 8 made C++-only Mesh a scope
// rule. §mesh-19's host router is the per-backend expansion that rule
// allows on demand; once it served requests as well as sends, the gate
// had nothing left to refuse, and a gate that cannot fire is a claim
// nothing checks.
//
// Removing it is the claim that a path exists, and it is paid for in
// `sce-build/tests/mesh_rpc_backend_contract.rs`: SCE_MESH.md §9.5's
// table (anchor `sce:mesh-rpc-backends`) names each backend's route, and
// the test holds every row to the template tree, to the lowering, and
// to the binary — each backend must generate §9.5's fixture, and a host
// route must say so on its manifest and carry the type in its output.

include!(concat!(env!("OUT_DIR"), "/mesh_router_trees.rs"));

/// Whether `language` renders Mesh through a generated transport router:
/// the template tree carries `templates/mesh/<lang>/`. The build script writes the
/// directories down (`MESH_ROUTER_TREES`), so a template compiles this crate again
/// only where it is the first or the last of its backend.
pub fn mesh_templates_exist_for(language: Language) -> bool {
    MESH_ROUTER_TREES.contains(&language.feature_tree_subdir())
}
