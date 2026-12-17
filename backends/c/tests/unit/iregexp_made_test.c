// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A text made a regular expression at run time (`regexp(t)`, docs/adr/0149, D3): the text
// where it is an I-Regexp within the bound of states, and otherwise the failure of the name
// every lane gives it, recorded where a statement's checked operations record theirs.

#include <sce/iregexp_made.h>

#include <stdbool.h>
#include <stdio.h>
#include <string.h>

enum { FRAMES = 16 };

static int failures = 0;

static void expect_made(const char *text, uint64_t states) {
    sce_iregexp_frame_t frames[FRAMES];
    sce_forge_algorithm_failure_t failure = {false, SCE_FORGE_ALGORITHM_OVERFLOW};
    const char *made = sce_iregexp_made_take(&failure, sce_iregexp_made(text, states, frames, FRAMES));
    if (failure.failed || strcmp(made, text) != 0) {
        fprintf(stderr, "FAIL: `%s` is no regular expression of %llu states\n", text, (unsigned long long)states);
        failures++;
    }
}

static void expect_failure(const char *text, uint64_t states, size_t frame_cap, sce_forge_algorithm_error_t want) {
    sce_iregexp_frame_t frames[FRAMES];
    sce_forge_algorithm_failure_t failure = {false, SCE_FORGE_ALGORITHM_OVERFLOW};
    const char *made = sce_iregexp_made_take(&failure, sce_iregexp_made(text, states, frames, frame_cap));
    if (!failure.failed || failure.error != want || strcmp(made, "") != 0) {
        fprintf(stderr, "FAIL: `%s` did not fail %s\n", text, sce_forge_algorithm_error_name(want));
        failures++;
    }
}

int main(void) {
    expect_made("a+(b|c)", 1024u);
    expect_made("abc", 4u);
    expect_failure("(a", 1024u, FRAMES, SCE_FORGE_ALGORITHM_INVALID_REGEXP);
    expect_failure("abcd", 4u, FRAMES, SCE_FORGE_ALGORITHM_REGEXP_TOO_LARGE);
    expect_failure("((a))", 1024u, 1u, SCE_FORGE_ALGORITHM_CAPACITY_EXCEEDED);
    if (strcmp(sce_forge_algorithm_error_name(SCE_FORGE_ALGORITHM_INVALID_REGEXP), "invalid-regexp") != 0 ||
        strcmp(sce_forge_algorithm_error_name(SCE_FORGE_ALGORITHM_REGEXP_TOO_LARGE), "regexp-too-large") != 0) {
        fprintf(stderr, "FAIL: a regexp failure is not named as every lane names it\n");
        failures++;
    }
    if (failures != 0) {
        fprintf(stderr, "%d failure(s)\n", failures);
        return 1;
    }
    printf("iregexp_made: all passed\n");
    return 0;
}
