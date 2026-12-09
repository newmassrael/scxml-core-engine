/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/*
 * The hosted tests' view of the deployment's critical section, the seams
 * `_sce_critical_enter` and `_sce_critical_exit` that the locked ring of ADR 0157
 * D3 runs under (sce/c/forge/queue_locked.h). sce_critical_host.c defines them over
 * one mutex and counts the sections entered, so a test can say that an operation
 * took the section without reading the lock's own state.
 */

#ifndef SCE_FORGE_TEST_HOST_CRITICAL_H
#define SCE_FORGE_TEST_HOST_CRITICAL_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* How many sections have been entered since the program started. */
uint64_t sce_critical_host_entries(void);

#ifdef __cplusplus
} /* extern "C" */
#endif

#endif /* SCE_FORGE_TEST_HOST_CRITICAL_H */
