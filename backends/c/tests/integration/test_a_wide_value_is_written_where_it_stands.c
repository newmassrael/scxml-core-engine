// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A C11 machine whose variables are a text of 262141 bytes and an optional value
// of one starts each at its literal, and a step assigns the optional value its
// absence, on a thread whose stack is 128 KiB, half the text (docs/adr/0175,
// D11). Each value is written where its variable stands, its bytes zeroed and
// the literal copied in, so no frame holds a value of the variable's size.
// Before, the text started as a compound literal of its buffer and the optional
// value as the answer of a function that returned it, each of automatic
// storage: a quarter of a megabyte in the frame of the start and of the step.
//
// The start and the step both run on the small thread. Its guard is larger than
// the bound, so a frame that held the value would fault on the guard rather than
// write past it into memory the thread does not own. The document is
// `integration_resources/a_wide_value_is_written_where_it_stands/`.

// pthread_attr_setguardsize is POSIX.1-2008's, which a strict C11 build declares only
// on request.
#define _POSIX_C_SOURCE 200809L

#include <pthread.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "../require_started.h"
#include "a_wide_value_is_written_where_it_stands_sm.h"

typedef a_wide_value_is_written_where_it_stands_t sm_t;

// Half the text.
#define SMALL_STACK ((size_t)128u * 1024u)
// Past any frame that would hold the value whole.
#define WIDE_GUARD ((size_t)1024u * 1024u)

// Static: the machine holds the variables at their bounds.
static sm_t sm;

static void *start_and_step_on_the_small_stack(void *unused) {
    (void)unused;
    REQUIRE_STARTED(a_wide_value_is_written_where_it_stands_init(&sm), PASTED_START_OK);

    a_wide_value_is_written_where_it_stands_event_t event;
    if (!a_wide_value_is_written_where_it_stands_resolve_event_by_name("clear", &event)) {
        (void)fprintf(stderr, "FAIL - the machine does not know the event clear\n");
        exit(1);
    }
    a_wide_value_is_written_where_it_stands_event_with_meta_t meta;
    memset(&meta, 0, sizeof(meta));
    meta.event = event;
    a_wide_value_is_written_where_it_stands_raise_external(&sm, &meta);
    a_wide_value_is_written_where_it_stands_step(&sm);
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

    const char *title = a_wide_value_is_written_where_it_stands_get_title(&sm);
    if (title == NULL || strcmp(title, "wide") != 0) {
        (void)fprintf(stderr, "FAIL - the text started on the small stack is \"%s\", not \"wide\"\n",
                      title == NULL ? "(null)" : title);
        return 1;
    }
    if (!a_wide_value_is_written_where_it_stands_get_was_held(&sm)) {
        (void)fprintf(stderr, "FAIL - the optional value did not start present\n");
        return 1;
    }
    if (!a_wide_value_is_written_where_it_stands_get_cleared(&sm)) {
        (void)fprintf(stderr, "FAIL - the optional value is still present after the step\n");
        return 1;
    }
    (void)printf("a_wide_value_is_written_where_it_stands: PASS\n");
    return 0;
}
