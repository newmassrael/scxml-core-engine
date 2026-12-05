/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/*
 * A hosted stand-in for the deployment's critical section, `_sce_critical_enter`
 * and `_sce_critical_exit` (ADR 0111 D4; ADR 0157 D3, the locked ring's lock), for
 * the tests of the locked ring: one mutex, which is what a hosted deployment
 * gives. It counts the sections entered, under the mutex, for the tests that
 * hold an operation to taking the section (host_critical.h). It is a test double
 * and nothing else; a deployment supplies the real pair.
 */

#include <pthread.h>
#include <stdint.h>

#include "host_critical.h"

static pthread_mutex_t g_critical_lock = PTHREAD_MUTEX_INITIALIZER;
static uint64_t g_entries = 0u;

void _sce_critical_enter(void);
void _sce_critical_exit(void);

void _sce_critical_enter(void) {
    (void)pthread_mutex_lock(&g_critical_lock);
    g_entries++;
}

void _sce_critical_exit(void) {
    (void)pthread_mutex_unlock(&g_critical_lock);
}

uint64_t sce_critical_host_entries(void) {
    uint64_t entries;
    (void)pthread_mutex_lock(&g_critical_lock);
    entries = g_entries;
    (void)pthread_mutex_unlock(&g_critical_lock);
    return entries;
}
