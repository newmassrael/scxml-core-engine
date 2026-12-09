// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A C11 machine assigns a join of strings whose longest text is 262141 bytes to a
// variable of that bound on a thread whose stack is 128 KiB, half the text
// (docs/adr/0175, D11). The join is written into the buffer the machine's scratch
// holds for joins, so no frame of the step holds a buffer of the join's bound.
// Before, the join was written into a compound literal of the bound and one byte,
// which has automatic storage: a quarter of a megabyte in the frame of the content
// function.
//
// The machine is started on the main thread, and the step that joins runs on the
// small thread. The thread's guard is larger than the bound, so a frame that held
// the text would fault on the guard rather than write past it into memory the
// thread does not own. The document is
// `integration_resources/a_join_of_wide_texts_runs_on_a_small_stack/`.

// pthread_attr_setguardsize is POSIX.1-2008's, which a strict C11 build declares only
// on request.
#define _POSIX_C_SOURCE 200809L

#include <pthread.h>
#include <stdio.h>
#include <string.h>

#include "../require_started.h"
#include "a_join_of_wide_texts_runs_on_a_small_stack_sm.h"

typedef a_join_of_wide_texts_runs_on_a_small_stack_t sm_t;

// Half the join's longest text.
#define SMALL_STACK ((size_t)128u * 1024u)
// Past any frame that would hold the text whole.
#define WIDE_GUARD ((size_t)1024u * 1024u)

// Static: the machine holds the variables and the scratch at their bounds.
static sm_t sm;

static void *join_on_the_small_stack(void *unused) {
    (void)unused;
    a_join_of_wide_texts_runs_on_a_small_stack_step(&sm);
    return NULL;
}

int main(void) {
    REQUIRE_STARTED(a_join_of_wide_texts_runs_on_a_small_stack_init(&sm), PASTED_START_OK);

    a_join_of_wide_texts_runs_on_a_small_stack_event_t event;
    if (!a_join_of_wide_texts_runs_on_a_small_stack_resolve_event_by_name("join", &event)) {
        (void)fprintf(stderr, "FAIL - the machine does not know the event join\n");
        return 1;
    }
    a_join_of_wide_texts_runs_on_a_small_stack_event_with_meta_t meta;
    memset(&meta, 0, sizeof(meta));
    meta.event = event;
    a_join_of_wide_texts_runs_on_a_small_stack_raise_external(&sm, &meta);

    pthread_attr_t attr;
    pthread_t thread;
    if (pthread_attr_init(&attr) != 0 || pthread_attr_setstacksize(&attr, SMALL_STACK) != 0 ||
        pthread_attr_setguardsize(&attr, WIDE_GUARD) != 0) {
        (void)fprintf(stderr, "FAIL - the thread's stack could not be sized\n");
        return 1;
    }
    if (pthread_create(&thread, &attr, join_on_the_small_stack, NULL) != 0) {
        (void)fprintf(stderr, "FAIL - the small thread could not be started\n");
        return 1;
    }
    (void)pthread_join(thread, NULL);
    (void)pthread_attr_destroy(&attr);

    const char *note = a_join_of_wide_texts_runs_on_a_small_stack_get_note(&sm);
    if (note == NULL || strcmp(note, "to ann!") != 0) {
        (void)fprintf(stderr, "FAIL - the join on the small stack is \"%s\", not \"to ann!\"\n",
                      note == NULL ? "(null)" : note);
        return 1;
    }
    (void)printf("a_join_of_wide_texts_runs_on_a_small_stack: PASS\n");
    return 0;
}
