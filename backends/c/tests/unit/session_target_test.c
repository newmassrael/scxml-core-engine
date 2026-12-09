// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A target that names a session by its id is read by one function in every
// lane (docs/adr/0214, the amendment of 2026-12-09). The cases live in
// tests/send_target/session_target_cases.json, read here with the event payload
// walker, and every case's `target` goes through sce_classify_send_target from
// the session `own`, which must answer the table's `kind` and, for a session,
// its `id`. Red if a location is decoded other than as RFC 3986's octets read
// as UTF-8, if a location naming no session is taken for some session, or if a
// written id is decoded.

#include <sce/send_target.h>
#include <sce/types.h>

#include "shared_table.h"

#include <stdio.h>
#include <string.h>

#ifndef SCE_SESSION_TARGET_TABLE
#error "SCE_SESSION_TARGET_TABLE names tests/send_target/session_target_cases.json; the build defines it"
#endif

enum { FIELD_CAP = 256, MIN_CASES = 20 };

static const char *kind_name(sce_send_target_kind_t kind) {
    switch (kind) {
    case SCE_SEND_TARGET_SELF:
        return "self";
    case SCE_SEND_TARGET_SESSION:
        return "session";
    case SCE_SEND_TARGET_UNREACHABLE:
        return "unreachable";
    default:
        return "another kind";
    }
}

static int check_session_target_case(const char *object, int index) {
    char name[FIELD_CAP];
    char target[FIELD_CAP];
    char own[FIELD_CAP];
    char kind[FIELD_CAP];
    char want_id[FIELD_CAP];
    const char *refusal = read_field(object, "name", name, sizeof(name), NULL);
    if (refusal == NULL) {
        refusal = read_field(object, "target", target, sizeof(target), NULL);
    }
    if (refusal == NULL) {
        refusal = read_field(object, "own", own, sizeof(own), NULL);
    }
    if (refusal == NULL) {
        refusal = read_field(object, "kind", kind, sizeof(kind), NULL);
    }
    if (refusal != NULL) {
        fprintf(stderr, "FAIL: case %d: the walker refused it: %s\n", index, refusal);
        return 1;
    }
    // `id` is written for a session alone.
    if (read_field(object, "id", want_id, sizeof(want_id), NULL) != NULL) {
        want_id[0] = '\0';
    }

    char id_buf[SCE_MAX_SESSION_ID_LEN];
    const char *id = NULL;
    const sce_send_target_kind_t got = sce_classify_send_target(target, own, id_buf, sizeof(id_buf), &id);
    if (strcmp(kind_name(got), kind) != 0) {
        fprintf(stderr, "FAIL: %s: read \"%s\" from \"%s\" as %s, the table says %s\n", name, target, own,
                kind_name(got), kind);
        return 1;
    }
    if (got == SCE_SEND_TARGET_SESSION && (id == NULL || strcmp(id, want_id) != 0)) {
        fprintf(stderr, "FAIL: %s: read \"%s\" as the session \"%s\", the table says \"%s\"\n", name, target,
                id != NULL ? id : "(none)", want_id);
        return 1;
    }
    return 0;
}

int main(void) {
    int failures = 0;
    const int cases = walk_table(SCE_SESSION_TARGET_TABLE, check_session_target_case, &failures);

    // A floor, not an equality: adding a case must not have to touch it, but
    // a table that stopped being read must not pass either.
    if (cases < MIN_CASES) {
        fprintf(stderr, "FAIL: the table produced only %d case(s)\n", cases);
        failures++;
    }
    if (failures != 0) {
        return 1;
    }
    printf("session targets: %d case(s) read as every lane reads them\n", cases);
    return 0;
}
