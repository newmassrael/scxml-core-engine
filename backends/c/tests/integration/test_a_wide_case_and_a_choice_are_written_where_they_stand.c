// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A C11 machine whose union variable holds a case of a text of 262141 bytes
// starts it at that case, and a step takes an optional text of that bound from
// an optional text of a smaller bound, on a thread whose stack is 128 KiB, half
// the text (docs/adr/0175, D11). The case's constructor starts the union where
// it stands, its bytes zeroed and its tag written, and the record is written
// into the case's member after it; the choice between the present value and the
// absence is written where the optional text stands, its flag read before
// either. Before, the constructor answered the union by value and the choice
// was a conditional of two optional values each answered by value, each of
// automatic storage: a quarter of a megabyte in the frame of the start and of
// the step.
//
// The start and the step both run on the small thread. Its guard is larger than
// the bound, so a frame that held the value would fault on the guard rather than
// write past it into memory the thread does not own. The document is
// `integration_resources/a_wide_case_and_a_choice_are_written_where_they_stand/`.

// pthread_attr_setguardsize is POSIX.1-2008's, which a strict C11 build declares only
// on request.
#define _POSIX_C_SOURCE 200809L

#include <pthread.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "../require_started.h"
#include "a_wide_case_and_a_choice_are_written_where_they_stand_sm.h"

typedef a_wide_case_and_a_choice_are_written_where_they_stand_t sm_t;

// Half the text.
#define SMALL_STACK ((size_t)128u * 1024u)
// Past any frame that would hold the value whole.
#define WIDE_GUARD ((size_t)1024u * 1024u)

// Static: the machine holds the variables at their bounds.
static sm_t sm;

static void *start_and_step_on_the_small_stack(void *unused) {
    (void)unused;
    REQUIRE_STARTED(a_wide_case_and_a_choice_are_written_where_they_stand_init(&sm), PASTED_START_OK);

    a_wide_case_and_a_choice_are_written_where_they_stand_event_t event;
    if (!a_wide_case_and_a_choice_are_written_where_they_stand_resolve_event_by_name("take", &event)) {
        (void)fprintf(stderr, "FAIL - the machine does not know the event take\n");
        exit(1);
    }
    a_wide_case_and_a_choice_are_written_where_they_stand_event_with_meta_t meta;
    memset(&meta, 0, sizeof(meta));
    meta.event = event;
    a_wide_case_and_a_choice_are_written_where_they_stand_raise_external(&sm, &meta);
    a_wide_case_and_a_choice_are_written_where_they_stand_step(&sm);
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

    if (!a_wide_case_and_a_choice_are_written_where_they_stand_get_was_note(&sm)) {
        (void)fprintf(stderr, "FAIL - the union did not start in the case its sets name\n");
        return 1;
    }
    if (!a_wide_case_and_a_choice_are_written_where_they_stand_get_taken(&sm)) {
        (void)fprintf(stderr, "FAIL - the wide optional text is absent after the step took a present one\n");
        return 1;
    }
    (void)printf("a_wide_case_and_a_choice_are_written_where_they_stand: PASS\n");
    return 0;
}
