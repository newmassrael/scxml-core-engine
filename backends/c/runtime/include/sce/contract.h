// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The observer of a host's contract (docs/adr/0111, D3, "A violation is
// reported through a seam, which costs nothing when it does nothing"), the C11
// runtime's spelling of the Rust crate `sce-contract-observer`.
//
// Every report the decision names goes to one seam, declared here and defined
// by the deployment as every C11 seam is (docs/adr/0110, D2): counters, a
// trace, a debug build's log. An empty definition is removed by link-time
// optimisation, so a deployment that observes nothing pays nothing, and one
// program is built either way. C11 has no destructor, so a value of SCE's is
// never ended by its drop here: of the four reports, the C11 runtime makes the
// ones that are no violation of the host's, an output whose handle's delivery
// had ended and a dialled instance no transition took.
//
// A program that includes a header which calls the seam, and calls what calls
// it, defines it; one that never does need not.

#ifndef SCE_CONTRACT_H
#define SCE_CONTRACT_H

#include <stddef.h>

#ifdef __cplusplus
extern "C" {
#endif

// What a host did with a value the runtime handed it, value for value with the
// Rust crate's `Report`.
typedef enum {
    // `link/dropped`: a link instance dropped without its close, a violation.
    SCE_CONTRACT_LINK_DROPPED = 0,
    // `handle/dropped`: a host handle dropped without its release, a
    // violation.
    SCE_CONTRACT_HANDLE_DROPPED = 1,
    // `handle/after-delivery-end`: an output addressed to a handle whose
    // delivery had ended, which the host's adapter did not run; the race of two
    // holders, not a violation.
    SCE_CONTRACT_HANDLE_AFTER_DELIVERY_END = 2,
    // `link/unclaimed`: the instance of a dial no transition took, which the
    // engine closed; no violation of the host's.
    SCE_CONTRACT_LINK_UNCLAIMED = 3
} sce_contract_report_t;

// The seam: `report` was made on the entry at `index` of its table (the
// instance's or the handle's place). Defined by the deployment.
void _sce_contract_violation(sce_contract_report_t report, size_t index);

#ifdef __cplusplus
}  // extern "C"
#endif

#endif  // SCE_CONTRACT_H
