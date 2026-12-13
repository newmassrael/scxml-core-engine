// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A C11 machine whose map holds records of a text of 262140 bytes puts a record
// at a key and takes the record at it whole into a variable of its schema, on a
// thread whose stack is 128 KiB, half the text (docs/adr/0175, D11). The map
// holds its records in the type their unit declares, and each crossing between
// that type and the machine's writes the record it makes through a pointer to
// where the machine's scratch or the variable holds it, reading the record it
// crosses through a const pointer, so no frame holds a record of the bound.
// Before, each crossing took the record by value and returned the one it made:
// half a megabyte in the step's frames.
//
// The start and the step both run on the small thread. Its guard is larger than
// the bound, so a frame that held the record would fault on the guard rather
// than write past it into memory the thread does not own. The document is
// `integration_resources/a_wide_record_crosses_into_a_map_where_it_is_held/`.

// pthread_attr_setguardsize is POSIX.1-2008's, which a strict C11 build declares only
// on request.
#define _POSIX_C_SOURCE 200809L

#include <pthread.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "../require_started.h"
#include "a_wide_record_crosses_into_a_map_where_it_is_held_sm.h"

typedef a_wide_record_crosses_into_a_map_where_it_is_held_t sm_t;

// Half the text.
#define SMALL_STACK ((size_t)128u * 1024u)
// Past any frame that would hold the record whole.
#define WIDE_GUARD ((size_t)1024u * 1024u)

// Static: the machine holds the map and the variables at their bounds.
static sm_t sm;

// The seed of the machine's map. The test reads no order of the map's entries, so
// any seed serves; a fixed one keeps every run the same.
#define MAP_SEED sce_map_seed_from_halves(UINT64_C(0x0123456789abcdef), UINT64_C(0xfedcba9876543210))

static void *start_and_step_on_the_small_stack(void *unused) {
    (void)unused;
    REQUIRE_STARTED(a_wide_record_crosses_into_a_map_where_it_is_held_init(&sm, MAP_SEED), PASTED_START_OK);

    a_wide_record_crosses_into_a_map_where_it_is_held_event_t event;
    if (!a_wide_record_crosses_into_a_map_where_it_is_held_resolve_event_by_name("put", &event)) {
        (void)fprintf(stderr, "FAIL - the machine does not know the event put\n");
        exit(1);
    }
    a_wide_record_crosses_into_a_map_where_it_is_held_event_with_meta_t meta;
    memset(&meta, 0, sizeof(meta));
    meta.event = event;
    a_wide_record_crosses_into_a_map_where_it_is_held_raise_external(&sm, &meta);
    a_wide_record_crosses_into_a_map_where_it_is_held_step(&sm);
    return NULL;
}

int main(void) {
    pthread_attr_t attr;
    pthread_t thread;
    if (pthread_attr_init(&attr) != 0 || pthread_attr_setstacksize(&attr, SMALL_STACK) != 0 ||
        pthread_attr_setguardsize(&attr, WIDE_GUARD) != 0) {
        (void)fprintf(stderr, "FAIL - the thread's stack could not be sized\n");
        return 1;
    }
    if (pthread_create(&thread, &attr, start_and_step_on_the_small_stack, NULL) != 0) {
        (void)fprintf(stderr, "FAIL - the small thread could not be started\n");
        return 1;
    }
    (void)pthread_join(thread, NULL);
    (void)pthread_attr_destroy(&attr);

    if (a_wide_record_crosses_into_a_map_where_it_is_held_get_count(&sm) != 7u) {
        (void)fprintf(stderr, "FAIL - the count of the record taken back is %u, not 7\n",
                      (unsigned)a_wide_record_crosses_into_a_map_where_it_is_held_get_count(&sm));
        return 1;
    }
    const char *copy = a_wide_record_crosses_into_a_map_where_it_is_held_get_copy(&sm);
    if (copy == NULL || strcmp(copy, "wide") != 0) {
        (void)fprintf(stderr, "FAIL - the text of the record taken back is \"%s\", not \"wide\"\n",
                      copy == NULL ? "(null)" : copy);
        return 1;
    }
    (void)printf("a_wide_record_crosses_into_a_map_where_it_is_held: PASS\n");
    return 0;
}
