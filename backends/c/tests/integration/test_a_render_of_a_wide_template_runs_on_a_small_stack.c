// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A C11 machine renders a text template whose longest text is 262140 bytes into a
// variable of that bound on a thread whose stack is 128 KiB, half the text
// (docs/adr/0175, amendment for C11 and C++). The buffer the template is written into
// is a member of the machine's scratch and the variable takes the text in place, so
// no frame of the step holds a value of the template's or the variable's bound.
// Before, the render wrote into a compound literal of MAX_LEN + 1 bytes, which has
// automatic storage: a quarter of a megabyte in the frame of the content function.
//
// The machine is started on the main thread, whose stack holds the starting values
// the machine is built from, and the step that renders runs on the small thread.
// The thread's guard is larger than the bound, so a frame that held the text would
// fault on the guard rather than write past it into memory the thread does not own.
// The document is `integration_resources/a_render_of_a_wide_template_runs_on_a_small_stack/`.

// pthread_attr_setguardsize is POSIX.1-2008's, which a strict C11 build declares only
// on request.
#define _POSIX_C_SOURCE 200809L

#include <pthread.h>
#include <stdio.h>
#include <string.h>

#include "../require_started.h"
#include "a_render_of_a_wide_template_runs_on_a_small_stack_sm.h"

typedef a_render_of_a_wide_template_runs_on_a_small_stack_t sm_t;

// Half the template's longest text.
#define SMALL_STACK ((size_t)128u * 1024u)
// Past any frame that would hold the text whole.
#define WIDE_GUARD ((size_t)1024u * 1024u)

// Static: the machine holds the variable, the hole and the scratch at their bounds.
static sm_t sm;

static void *render_on_the_small_stack(void *unused) {
    (void)unused;
    a_render_of_a_wide_template_runs_on_a_small_stack_step(&sm);
    return NULL;
}

int main(void) {
    REQUIRE_STARTED(a_render_of_a_wide_template_runs_on_a_small_stack_init(&sm), PASTED_START_OK);

    a_render_of_a_wide_template_runs_on_a_small_stack_event_t event;
    if (!a_render_of_a_wide_template_runs_on_a_small_stack_resolve_event_by_name("render", &event)) {
        (void)fprintf(stderr, "FAIL - the machine does not know the event render\n");
        return 1;
    }
    a_render_of_a_wide_template_runs_on_a_small_stack_event_with_meta_t meta;
    memset(&meta, 0, sizeof(meta));
    meta.event = event;
    a_render_of_a_wide_template_runs_on_a_small_stack_raise_external(&sm, &meta);

    pthread_attr_t attr;
    pthread_t thread;
    if (pthread_attr_init(&attr) != 0 || pthread_attr_setstacksize(&attr, SMALL_STACK) != 0 ||
        pthread_attr_setguardsize(&attr, WIDE_GUARD) != 0) {
        (void)fprintf(stderr, "FAIL - the thread's stack could not be sized\n");
        return 1;
    }
    if (pthread_create(&thread, &attr, render_on_the_small_stack, NULL) != 0) {
        (void)fprintf(stderr, "FAIL - the small thread could not be started\n");
        return 1;
    }
    (void)pthread_join(thread, NULL);
    (void)pthread_attr_destroy(&attr);

    const char *note = a_render_of_a_wide_template_runs_on_a_small_stack_get_note(&sm);
    if (note == NULL || strcmp(note, "to ann") != 0) {
        (void)fprintf(stderr, "FAIL - the rendering on the small stack is \"%s\", not \"to ann\"\n",
                      note == NULL ? "(null)" : note);
        return 1;
    }
    (void)printf("a_render_of_a_wide_template_runs_on_a_small_stack: PASS\n");
    return 0;
}
