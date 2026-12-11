// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A C11 algorithm is lent a record of a text of 262141 bytes and writes the
// record it returns where its caller holds it, on a thread whose stack is
// 128 KiB, half the text (docs/adr/0175, D11). `page_kept` takes the page by a
// const pointer and writes it through the place its caller hands it after the
// page; `page_relayed` hands the pointer it was lent and the place it was
// handed on to `page_kept`, and answers whether it wrote the page, recording
// its `precondition` failure where it did not; `page_counted` reads a field
// through the pointer and writes the number it answers through the place;
// `page_screened` calls `page_relayed` for nothing but its failure, handing it
// no place, and `page_kept` handed no place writes none; `page_restamped`
// hands the place it was handed on to `page_stamped` with an argument that can
// overflow, which it computes and whose failure it reads before the call, so
// where the argument fails the place is left as it was handed.
// Before, each took the record by value and returned it by value or in a result
// struct, a quarter of a megabyte in each frame of the chain.
//
// Every call runs on the small thread. Its guard is larger than the bound, so a
// frame that held the record would fault on the guard rather than write past it
// into memory the thread does not own. The documents are
// `integration_resources/a_wide_record_crosses_an_algorithm_on_a_small_stack/`.

// pthread_attr_setguardsize is POSIX.1-2008's, which a strict C11 build declares only
// on request.
#define _POSIX_C_SOURCE 200809L

#include <pthread.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "page_counted.h"
#include "page_kept.h"
#include "page_relayed.h"
#include "page_restamped.h"
#include "page_screened.h"

// The bound of the page's text.
#define TEXT_BOUND ((size_t)262141u)
// Half the text.
#define SMALL_STACK ((size_t)128u * 1024u)
// Past any frame that would hold the record whole.
#define WIDE_GUARD ((size_t)1024u * 1024u)

// Static: each is a quarter of a megabyte.
static WidePagePayload_t given;
static WidePagePayload_t kept;
static WidePagePayload_t relayed;
static WidePagePayload_t refused;
static WidePagePayload_t restamped;
static WidePagePayload_t unstamped;

// What the calls on the small thread answered, read after it is joined.
static bool relayed_written;
static bool refused_written;
static sce_forge_algorithm_error_t refused_why;
static bool counted_written;
static uint32_t counted;
static bool overflowed_written;
static uint32_t past;
static bool screened_written;
static uint32_t screened;
static bool screen_refused_written;
static uint32_t screen_refused;
static sce_forge_algorithm_error_t screen_refused_why;
static bool overflowed_failed;
static sce_forge_algorithm_error_t overflowed_why;
static bool restamped_written;
static bool unstamped_written;
static sce_forge_algorithm_error_t unstamped_why;

static void *call_on_the_small_stack(void *unused) {
    (void)unused;
    page_kept(&given, &kept);
    // A caller that keeps none of the page hands no place.
    page_kept(&given, NULL);

    sce_forge_algorithm_failure_t failure = {false, SCE_FORGE_ALGORITHM_OVERFLOW};
    relayed_written = page_relayed(&given, &relayed, &failure);

    sce_forge_algorithm_failure_t counting = {false, SCE_FORGE_ALGORITHM_OVERFLOW};
    counted_written = page_counted(&given, 5u, &counted, &counting);

    // Seeded with another failure, so the one the call records is read and not
    // the seed; the place is seeded too, which a call that fails leaves as it was.
    past = 77u;
    sce_forge_algorithm_failure_t overflow = {false, SCE_FORGE_ALGORITHM_PRECONDITION};
    overflowed_written = page_counted(&given, UINT32_MAX, &past, &overflow);
    overflowed_failed = overflow.failed;
    overflowed_why = overflow.error;

    sce_forge_algorithm_failure_t restamping = {false, SCE_FORGE_ALGORITHM_PRECONDITION};
    restamped_written = page_restamped(&given, 4u, &restamped, &restamping);

    // A stamp whose next is past a uint32: the argument fails, and the place,
    // seeded, is left as it was, since the failure is read before the call that
    // would write it is made. The failure record is seeded with another failure,
    // so the one the call records is read.
    unstamped.count = 33u;
    unstamped.text.data[0] = 'u';
    unstamped.text.data[1] = '\0';
    sce_forge_algorithm_failure_t unstamping = {false, SCE_FORGE_ALGORITHM_PRECONDITION};
    unstamped_written = page_restamped(&given, UINT32_MAX, &unstamped, &unstamping);
    unstamped_why = unstamping.error;

    sce_forge_algorithm_failure_t screening = {false, SCE_FORGE_ALGORITHM_OVERFLOW};
    screened_written = page_screened(&given, &screened, &screening);

    // A count the precondition refuses: the page is not written, the failure is.
    given.count = 100u;
    sce_forge_algorithm_failure_t screen_refusal = {false, SCE_FORGE_ALGORITHM_OVERFLOW};
    screen_refused = 55u;
    screen_refused_written = page_screened(&given, &screen_refused, &screen_refusal);
    screen_refused_why = screen_refusal.error;
    sce_forge_algorithm_failure_t refusal = {false, SCE_FORGE_ALGORITHM_OVERFLOW};
    refused_written = page_relayed(&given, &refused, &refusal);
    refused_why = refusal.error;
    return NULL;
}

// Whether `page` holds the text and the count `given` held for the calls that
// wrote it.
static bool holds_the_given_page(const WidePagePayload_t *page) {
    return page->count == 7u && memcmp(page->text.data, given.text.data, TEXT_BOUND + 1u) == 0;
}

int main(void) {
    memset(given.text.data, 'w', TEXT_BOUND);
    given.text.data[TEXT_BOUND] = '\0';
    given.count = 7u;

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
    if (!holds_the_given_page(&kept)) {
        (void)fprintf(stderr, "FAIL - page_kept did not write the page it was lent\n");
        ++failures;
    }
    if (!relayed_written || !holds_the_given_page(&relayed)) {
        (void)fprintf(stderr, "FAIL - page_relayed did not write the page its callee wrote\n");
        ++failures;
    }
    if (!counted_written || counted != 12u) {
        (void)fprintf(stderr, "FAIL - page_counted answered %d with %u, expected 12\n", (int)counted_written,
                      (unsigned)counted);
        ++failures;
    }
    if (overflowed_written || !overflowed_failed || overflowed_why != SCE_FORGE_ALGORITHM_OVERFLOW) {
        (void)fprintf(stderr, "FAIL - page_counted wrote a count past a uint32\n");
        ++failures;
    }
    if (past != 77u) {
        (void)fprintf(stderr, "FAIL - page_counted wrote %u into its place and failed\n", (unsigned)past);
        ++failures;
    }
    if (!restamped_written || restamped.count != 5u ||
        memcmp(restamped.text.data, given.text.data, TEXT_BOUND + 1u) != 0) {
        (void)fprintf(stderr, "FAIL - page_restamped did not write the page page_stamped made\n");
        ++failures;
    }
    if (unstamped_written || unstamped_why != SCE_FORGE_ALGORITHM_OVERFLOW) {
        (void)fprintf(stderr, "FAIL - page_restamped wrote a page whose stamp is past a uint32\n");
        ++failures;
    }
    if (unstamped.count != 33u || unstamped.text.data[0] != 'u' || unstamped.text.data[1] != '\0') {
        (void)fprintf(stderr, "FAIL - page_restamped wrote its place before it read the failure of an argument\n");
        ++failures;
    }
    if (!screened_written || screened != 7u) {
        (void)fprintf(stderr, "FAIL - page_screened answered %d with %u, expected 7\n", (int)screened_written,
                      (unsigned)screened);
        ++failures;
    }
    if (screen_refused_written || screen_refused_why != SCE_FORGE_ALGORITHM_PRECONDITION || screen_refused != 55u) {
        (void)fprintf(stderr, "FAIL - page_screened did not pass on the failure of the call it made\n");
        ++failures;
    }
    if (refused_written || refused_why != SCE_FORGE_ALGORITHM_PRECONDITION) {
        (void)fprintf(stderr, "FAIL - page_relayed wrote a page its precondition refuses\n");
        ++failures;
    }
    if (failures != 0) {
        return 1;
    }
    (void)printf("a_wide_record_crosses_an_algorithm_on_a_small_stack: PASS\n");
    return 0;
}
