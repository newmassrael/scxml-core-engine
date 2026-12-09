// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A C11 algorithm builds the wide value it returns, a record, an optional
// record and a union, each holding a text of 262141 bytes, where its caller's
// place stands from the local's declaration on, on a thread whose stack is
// 128 KiB, half the text (docs/adr/0175, D11). `page_made` writes each field of
// its record there and fills its text in the buffer there, from the page it is
// lent and then from a literal; `page_picked` zeroes the place for its absent
// value and writes the page and the flag there for the present one;
// `leaf_made` starts its union there by the constructor of its case and writes
// the case's record into the case's member there. Before, each wrote a value a
// helper answered by value, the text's buffer, the optional record or the
// union, a quarter of a megabyte in a frame of the chain.
//
// Every call runs on the small thread. Its guard is larger than the bound, so a
// frame that held the value would fault on the guard rather than write past it
// into memory the thread does not own. The documents are
// `integration_resources/a_wide_value_an_algorithm_returns_is_built_where_its_caller_holds_it/`.

// pthread_attr_setguardsize is POSIX.1-2008's, which a strict C11 build declares only
// on request.
#define _POSIX_C_SOURCE 200809L

#include <pthread.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "leaf_made.h"
#include "page_made.h"
#include "page_picked.h"

// The bound of the page's text.
#define TEXT_BOUND ((size_t)262141u)
// Half the text.
#define SMALL_STACK ((size_t)128u * 1024u)
// Past any frame that would hold the value whole.
#define WIDE_GUARD ((size_t)1024u * 1024u)

// Static: each is a quarter of a megabyte.
static WidePagePayload_t given;
static WidePagePayload_t empty;
static WidePagePayload_t made;
static sce_optional_record_WidePagePayload_t picked;
static sce_optional_record_WidePagePayload_t missed;
static wide_leaf_t leaf;

static void *call_on_the_small_stack(void *unused) {
    (void)unused;
    page_made(&given, 9u, &made);
    page_picked(&given, &picked);
    page_picked(&empty, &missed);
    leaf_made(&given, &leaf);
    return NULL;
}

// Whether the text of `page` is `given`'s, every byte of its buffer.
static bool holds_the_given_text(const WidePagePayload_t *page) {
    return memcmp(page->text.data, given.text.data, TEXT_BOUND + 1u) == 0;
}

// Whether the buffer of `page`'s text holds `text` and nothing after it, every
// byte past the text zero.
static bool holds_only(const WidePagePayload_t *page, const char *text) {
    const size_t len = strlen(text);
    if (memcmp(page->text.data, text, len) != 0) {
        return false;
    }
    for (size_t at = len; at <= TEXT_BOUND; ++at) {
        if (page->text.data[at] != '\0') {
            return false;
        }
    }
    return true;
}

int main(void) {
    memset(given.text.data, 'w', TEXT_BOUND);
    given.text.data[TEXT_BOUND] = '\0';
    given.count = 7u;
    empty.count = 0u;
    // Each place is seeded with bytes the calls must replace, so a value left
    // in part reads as the seed.
    memset(&made, 'x', sizeof(made));
    memset(&picked, 'x', sizeof(picked));
    memset(&missed, 'x', sizeof(missed));
    memset(&leaf, 'x', sizeof(leaf));

    pthread_attr_t attr;
    pthread_t thread;
    if (pthread_attr_init(&attr) != 0 || pthread_attr_setstacksize(&attr, SMALL_STACK) != 0 ||
        pthread_attr_setguardsize(&attr, WIDE_GUARD) != 0) {
        (void)fprintf(stderr, "FAIL - the thread's stack could not be sized\n");
        return 1;
    }
    if (pthread_create(&thread, &attr, call_on_the_small_stack, NULL) != 0) {
        (void)fprintf(stderr, "FAIL - the small thread could not be started\n");
        return 1;
    }
    (void)pthread_join(thread, NULL);
    (void)pthread_attr_destroy(&attr);

    int failures = 0;
    if (made.count != 9u || !holds_only(&made, "made")) {
        (void)fprintf(stderr, "FAIL - page_made wrote count %u and not the text 'made' alone\n", (unsigned)made.count);
        ++failures;
    }
    if (!picked.present || picked.value.count != 7u || !holds_the_given_text(&picked.value)) {
        (void)fprintf(stderr, "FAIL - page_picked did not write the page it was lent\n");
        ++failures;
    }
    if (missed.present || missed.value.count != 0u || !holds_only(&missed.value, "")) {
        (void)fprintf(stderr, "FAIL - page_picked did not write the absent value whole\n");
        ++failures;
    }
    if (leaf.tag != PAGE_KIND_SHEET || leaf.as.sheet.count != 7u || !holds_the_given_text(&leaf.as.sheet)) {
        (void)fprintf(stderr, "FAIL - leaf_made did not write the sheet of the page it was lent\n");
        ++failures;
    }
    if (failures != 0) {
        return 1;
    }
    (void)printf("a_wide_value_an_algorithm_returns_is_built_where_its_caller_holds_it: PASS\n");
    return 0;
}
