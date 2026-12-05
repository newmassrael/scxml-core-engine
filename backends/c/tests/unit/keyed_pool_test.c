// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The keyed pool a host keeps in storage it lends (sce/keyed_pool.h; docs/adr/0113,
// D7 as amended on 2026-12-05) keeps the rule of tests/mesh/keyed_pool_bounded.json,
// the table sce_rust_runtime::keyed_pool is held to as well: which instance an input
// reaches, when one starts, when one is removed, and when an input reaches none. The
// host here keeps in each slot an instance that counts the inputs it took since its
// start, and checks that the pool never hands an input to a slot it did not start,
// never ends one twice, and leaves nothing started once it is closed.

#include <sce/keyed_pool.h>

#include "shared_table.h"

#include <stdio.h>
#include <string.h>

#ifndef SCE_KEYED_POOL_TABLE
#error "SCE_KEYED_POOL_TABLE names tests/mesh/keyed_pool_bounded.json; the build defines it"
#endif

// The room each slot has for a key, which the table names `key_room`; the most
// slots a case lends; room for one text of a case; the fewest cases the table holds.
enum { KEY_ROOM = 8, MAX_LENT = 8, MAX_REFUSED = 4, MIN_CASES = 12 };

// Room for any text of the table, its terminator included: a case's name, and a
// key, which may be a byte past the widest key a plan names (256 bytes, the bound
// of a name a host gives) so that a case can hold a key past its bound. A text
// longer than that is refused by `read_text`, which names the field and the reason,
// and is never cut short.
enum { TEXT_CAP = 512 };

// The host: one counting instance per slot, and the keys whose start it refuses.
typedef struct {
    size_t count[MAX_LENT];
    bool ended[MAX_LENT];
    bool started[MAX_LENT];
    char refused[MAX_REFUSED][TEXT_CAP];
    size_t refused_len[MAX_REFUSED];
    size_t refused_count;
    size_t visited;
    int breaches;
    const char *name;
} counting_host_t;

static bool host_start(void *host, size_t slot, const uint8_t *key, size_t key_len) {
    counting_host_t *h = (counting_host_t *)host;
    if (slot >= MAX_LENT || h->started[slot]) {
        fprintf(stderr, "FAIL: %s: slot %zu was started while it held an instance\n", h->name, slot);
        h->breaches++;
        return false;
    }
    for (size_t k = 0u; k < h->refused_count; k++) {
        if (h->refused_len[k] == key_len && (key_len == 0u || memcmp(h->refused[k], key, key_len) == 0)) {
            return false;
        }
    }
    h->count[slot] = 0u;
    h->ended[slot] = false;
    h->started[slot] = true;
    return true;
}

static bool host_has_ended(void *host, size_t slot) {
    counting_host_t *h = (counting_host_t *)host;
    if (slot >= MAX_LENT || !h->started[slot]) {
        fprintf(stderr, "FAIL: %s: slot %zu was asked of while it held no instance\n", h->name, slot);
        h->breaches++;
        return false;
    }
    return h->ended[slot];
}

static void host_end(void *host, size_t slot) {
    counting_host_t *h = (counting_host_t *)host;
    if (slot >= MAX_LENT || !h->started[slot]) {
        fprintf(stderr, "FAIL: %s: slot %zu was ended while it held no instance\n", h->name, slot);
        h->breaches++;
        return;
    }
    h->started[slot] = false;
}

static const sce_keyed_pool_ops_t counting_ops = {host_start, host_has_ended, host_end};

// The instance in `slot` takes `input`: `hit` counts one, `end` counts one and
// ends its run.
static void take(counting_host_t *h, size_t slot, const char *input) {
    if (slot >= MAX_LENT || !h->started[slot] || h->ended[slot]) {
        fprintf(stderr, "FAIL: %s: slot %zu was handed an input with no running instance\n", h->name, slot);
        h->breaches++;
        return;
    }
    h->count[slot]++;
    if (strcmp(input, "end") == 0) {
        h->ended[slot] = true;
    } else if (strcmp(input, "hit") != 0) {
        fprintf(stderr, "FAIL: %s: an input is \"hit\" or \"end\", got \"%s\"\n", h->name, input);
        h->breaches++;
    }
}

static void deliver_input(void *host, size_t slot, const void *input) {
    take((counting_host_t *)host, slot, (const char *)input);
}

static void visit_input(void *host, size_t slot, const uint8_t *key, size_t key_len, void *context) {
    counting_host_t *h = (counting_host_t *)host;
    if (key_len > KEY_ROOM || (key_len > 0u && key == NULL)) {
        fprintf(stderr, "FAIL: %s: slot %zu was visited with no key it could hold\n", h->name, slot);
        h->breaches++;
    }
    h->visited++;
    take(h, slot, (const char *)context);
}

// The text field `field` of the object at `object` into `out`, which has room for
// TEXT_CAP bytes, and its length in `*len` when `len` is not NULL. 0 when it was
// read whole; otherwise 1, the field and the walker's reason told under `where`.
static int read_text(const char *object, const char *field, char *out, size_t *len, const char *where) {
    const char *refusal = read_field(object, field, out, TEXT_CAP, len);
    if (refusal != NULL) {
        fprintf(stderr, "FAIL: %s: `%s` %s (room for %d bytes)\n", where, field, refusal, (int)TEXT_CAP - 1);
        return 1;
    }
    return 0;
}

// A whole number the object at `object` names, or -1 when it names none.
static long number_of(const char *object, const char *name) {
    const char *p = sce_payload_find_in(object, name);
    if (p == NULL || *p < '0' || *p > '9') {
        return -1;
    }
    return strtol(p, NULL, 10);
}

// Whether the object at `object` names `name` as true; `*found` is whether it is
// true or false at all.
static bool flag_of(const char *object, const char *name, bool *found) {
    const char *p = sce_payload_find_in(object, name);
    *found = p != NULL && (strncmp(p, "true", 4) == 0 || strncmp(p, "false", 5) == 0);
    return p != NULL && strncmp(p, "true", 4) == 0;
}

// Past one element of an array to the next, or to its `]`.
static const char *element_after(const char *after) {
    if (after == NULL) {
        return NULL;
    }
    after = sce_payload_skip_space(after);
    return *after == ',' ? sce_payload_skip_space(after + 1) : after;
}

// The keys of `refuse_start`, when the case names them. The failures it found.
static int read_refused(const char *object, counting_host_t *h) {
    const char *p = sce_payload_find_in(object, "refuse_start");
    if (p == NULL) {
        return 0;
    }
    if (*p != '[') {
        fprintf(stderr, "FAIL: %s: refuse_start is not a list\n", h->name);
        return 1;
    }
    p = sce_payload_skip_space(p + 1);
    while (p != NULL && *p == '"') {
        if (h->refused_count == MAX_REFUSED) {
            fprintf(stderr, "FAIL: %s: refuse_start names more keys than the test keeps\n", h->name);
            return 1;
        }
        sce_payload_sink_t sink;
        memset(&sink, 0, sizeof(sink));
        sink.text = h->refused[h->refused_count];
        sink.cap = TEXT_CAP;
        const char *refusal = sce_payload_walk_text(p, &sink);
        if (refusal != NULL) {
            fprintf(stderr, "FAIL: %s: key %zu of `refuse_start` %s (room for %d bytes)\n", h->name, h->refused_count,
                    refusal, (int)TEXT_CAP - 1);
            return 1;
        }
        h->refused_len[h->refused_count] = sink.len;
        h->refused_count++;
        p = element_after(sce_payload_skip_string(p));
    }
    if (p == NULL || *p != ']') {
        fprintf(stderr, "FAIL: %s: refuse_start holds an element that is not a key\n", h->name);
        return 1;
    }
    return 0;
}

static const char *lend_word(sce_keyed_pool_lend_t lend) {
    switch (lend) {
    case SCE_KEYED_POOL_LENT:
        return "lent";
    case SCE_KEYED_POOL_LEND_NO_SLOT:
        return "no_slot";
    case SCE_KEYED_POOL_LEND_PAST_BOUND:
        return "past_bound";
    case SCE_KEYED_POOL_LEND_KEY_ROOM_SHORT:
        return "key_room_short";
    }
    return "?";
}

static const char *outcome_word(sce_keyed_pool_outcome_t outcome) {
    switch (outcome) {
    case SCE_KEYED_POOL_DELIVERED:
        return "delivered";
    case SCE_KEYED_POOL_KEY_REFUSED:
        return "key_refused";
    case SCE_KEYED_POOL_SHED:
        return "shed";
    case SCE_KEYED_POOL_START_REFUSED:
        return "start_refused";
    }
    return "?";
}

// One `each` step: every live instance takes the input. The failures it found.
static int each_step(sce_keyed_pool_t *pool, counting_host_t *h, const char *step, int at) {
    char where[TEXT_CAP + 32];
    (void)snprintf(where, sizeof(where), "%s: step %d", h->name, at);
    char input[TEXT_CAP];
    if (read_text(step, "each", input, NULL, where) != 0) {
        return 1;
    }
    h->visited = 0u;
    const size_t removed = sce_keyed_pool_each(pool, visit_input, input);
    int failures = 0;
    if ((long)h->visited != number_of(step, "visited")) {
        fprintf(stderr, "FAIL: %s: step %d: visited %zu\n", h->name, at, h->visited);
        failures++;
    }
    if ((long)removed != number_of(step, "removed")) {
        fprintf(stderr, "FAIL: %s: step %d: removed %zu\n", h->name, at, removed);
        failures++;
    }
    return failures;
}

// One delivery step: the input reaches the instance of its key, or none. The
// failures it found.
static int deliver_step(sce_keyed_pool_t *pool, counting_host_t *h, const char *step, int at) {
    char where[TEXT_CAP + 32];
    (void)snprintf(where, sizeof(where), "%s: step %d", h->name, at);
    char key[TEXT_CAP];
    char input[TEXT_CAP];
    char want[TEXT_CAP];
    size_t key_len = 0u;
    if (read_text(step, "key", key, &key_len, where) != 0 || read_text(step, "input", input, NULL, where) != 0 ||
        read_text(step, "answer", want, NULL, where) != 0) {
        return 1;
    }
    const sce_keyed_pool_answer_t answer =
        sce_keyed_pool_deliver(pool, (const uint8_t *)key, key_len, deliver_input, input);
    int failures = 0;
    if (strcmp(outcome_word(answer.outcome), want) != 0) {
        fprintf(stderr, "FAIL: %s: step %d: answered %s, the table says %s\n", h->name, at,
                outcome_word(answer.outcome), want);
        return 1;
    }
    if (answer.outcome != SCE_KEYED_POOL_DELIVERED) {
        if (answer.slot != SIZE_MAX || answer.started || answer.ended) {
            fprintf(stderr, "FAIL: %s: step %d: an input no instance took names a slot\n", h->name, at);
            failures++;
        }
        return failures;
    }
    bool found_started = false;
    bool found_ended = false;
    const bool started = flag_of(step, "started", &found_started);
    const bool ended = flag_of(step, "ended", &found_ended);
    if (!found_started || !found_ended) {
        fprintf(stderr, "FAIL: %s: step %d: a delivered step names started and ended\n", h->name, at);
        return 1;
    }
    if (answer.started != started || answer.ended != ended) {
        fprintf(stderr, "FAIL: %s: step %d: started %d ended %d, the table says %d %d\n", h->name, at,
                (int)answer.started, (int)answer.ended, (int)started, (int)ended);
        failures++;
    }
    if (answer.slot >= MAX_LENT || (long)h->count[answer.slot] != number_of(step, "count")) {
        fprintf(stderr, "FAIL: %s: step %d: the instance holds a count of %zu\n", h->name, at,
                answer.slot < MAX_LENT ? h->count[answer.slot] : (size_t)0u);
        failures++;
    }
    return failures;
}

// The steps of a case whose run was lent. The failures they found.
static int run_steps(sce_keyed_pool_t *pool, counting_host_t *h, const char *object) {
    const char *p = sce_payload_find_in(object, "steps");
    if (p == NULL || *p != '[') {
        fprintf(stderr, "FAIL: %s: a run that was lent has steps\n", h->name);
        return 1;
    }
    int failures = 0;
    int at = 0;
    p = sce_payload_skip_space(p + 1);
    while (p != NULL && *p == '{') {
        failures += sce_payload_find_in(p, "each") != NULL ? each_step(pool, h, p, at) : deliver_step(pool, h, p, at);
        if ((long)sce_keyed_pool_live(pool) != number_of(p, "live")) {
            fprintf(stderr, "FAIL: %s: step %d: %zu live\n", h->name, at, sce_keyed_pool_live(pool));
            failures++;
        }
        at++;
        p = element_after(sce_payload_skip_container(p));
    }
    if (p == NULL || *p != ']') {
        fprintf(stderr, "FAIL: %s: a step is not an object\n", h->name);
        failures++;
    }
    return failures;
}

static int run_case(const char *object, int index) {
    char where[32];
    (void)snprintf(where, sizeof(where), "case %d", index);
    char name[TEXT_CAP];
    if (read_text(object, "name", name, NULL, where) != 0) {
        return 1;
    }
    char key[TEXT_CAP];
    char lend[TEXT_CAP];
    if (read_text(object, "key", key, NULL, name) != 0 || read_text(object, "lend", lend, NULL, name) != 0) {
        return 1;
    }
    const long max_key_bytes = number_of(object, "max_key_bytes");
    const long max_live = number_of(object, "max_live");
    const long lent = number_of(object, "lent");
    if (max_key_bytes < 0 || max_live < 0 || lent < 0 || lent > MAX_LENT) {
        fprintf(stderr, "FAIL: %s: max_key_bytes, max_live and lent are counts, lent at most %d\n", name,
                (int)MAX_LENT);
        return 1;
    }
    sce_keyed_pool_plan_t plan;
    if (strcmp(key, "client") == 0) {
        plan.key = SCE_KEYED_POOL_KEY_CLIENT;
    } else if (strcmp(key, "one") == 0) {
        plan.key = SCE_KEYED_POOL_KEY_ONE;
    } else {
        fprintf(stderr, "FAIL: %s: key is \"client\" or \"one\", got \"%s\"\n", name, key);
        return 1;
    }
    plan.max_key_bytes = (size_t)max_key_bytes;
    plan.max_live = (size_t)max_live;

    counting_host_t host;
    memset(&host, 0, sizeof(host));
    host.name = name;
    int failures = read_refused(object, &host);

    sce_keyed_pool_slot_t slots[MAX_LENT] = {
        SCE_KEYED_POOL_SLOT_EMPTY, SCE_KEYED_POOL_SLOT_EMPTY, SCE_KEYED_POOL_SLOT_EMPTY, SCE_KEYED_POOL_SLOT_EMPTY,
        SCE_KEYED_POOL_SLOT_EMPTY, SCE_KEYED_POOL_SLOT_EMPTY, SCE_KEYED_POOL_SLOT_EMPTY, SCE_KEYED_POOL_SLOT_EMPTY};
    uint8_t keys[MAX_LENT * KEY_ROOM];
    sce_keyed_pool_t pool;
    const sce_keyed_pool_lend_t taken =
        sce_keyed_pool_over(&pool, plan, slots, (size_t)lent, keys, KEY_ROOM, &counting_ops, &host);
    if (strcmp(lend_word(taken), lend) != 0) {
        fprintf(stderr, "FAIL: %s: the run was %s, the table says %s\n", name, lend_word(taken), lend);
        return failures + 1;
    }
    if (taken != SCE_KEYED_POOL_LENT) {
        return failures + host.breaches;
    }
    if (sce_keyed_pool_limit(&pool) != (size_t)lent) {
        fprintf(stderr, "FAIL: %s: a pool of %ld slots has a limit of %zu\n", name, lent, sce_keyed_pool_limit(&pool));
        failures++;
    }
    failures += run_steps(&pool, &host, object);

    // Closed, the pool holds nothing and has ended every instance it started.
    sce_keyed_pool_close(&pool);
    for (size_t slot = 0u; slot < MAX_LENT; slot++) {
        if (host.started[slot]) {
            fprintf(stderr, "FAIL: %s: slot %zu holds an instance after the pool closed\n", name, slot);
            failures++;
        }
    }
    if (sce_keyed_pool_live(&pool) != 0u) {
        fprintf(stderr, "FAIL: %s: a closed pool has %zu live\n", name, sce_keyed_pool_live(&pool));
        failures++;
    }
    return failures + host.breaches;
}

// The instance of a key is found by its key, and only while it is live; under
// `key_from: none` the one instance is found by any key. The failures it found.
static int find_reads_the_key_as_deliver_does(void) {
    int failures = 0;
    counting_host_t host;
    memset(&host, 0, sizeof(host));
    host.name = "find";
    sce_keyed_pool_slot_t slots[2] = {SCE_KEYED_POOL_SLOT_EMPTY, SCE_KEYED_POOL_SLOT_EMPTY};
    uint8_t keys[2 * KEY_ROOM];
    sce_keyed_pool_t pool;
    const sce_keyed_pool_plan_t client = {SCE_KEYED_POOL_KEY_CLIENT, 4u, 2u};
    if (sce_keyed_pool_over(&pool, client, slots, 2u, keys, KEY_ROOM, &counting_ops, &host) != SCE_KEYED_POOL_LENT) {
        fprintf(stderr, "FAIL: find: two slots of room were refused\n");
        return 1;
    }
    size_t slot = SIZE_MAX;
    (void)sce_keyed_pool_deliver(&pool, (const uint8_t *)"a", 1u, deliver_input, "hit");
    (void)sce_keyed_pool_deliver(&pool, (const uint8_t *)"b", 1u, deliver_input, "hit");
    if (!sce_keyed_pool_find(&pool, (const uint8_t *)"b", 1u, &slot) || slot != 1u) {
        fprintf(stderr, "FAIL: find: the second key is not in the second slot\n");
        failures++;
    }
    if (sce_keyed_pool_find(&pool, (const uint8_t *)"ab", 2u, &slot) ||
        sce_keyed_pool_find(&pool, (const uint8_t *)"", 0u, &slot)) {
        fprintf(stderr, "FAIL: find: a key no instance holds was found\n");
        failures++;
    }
    (void)sce_keyed_pool_deliver(&pool, (const uint8_t *)"a", 1u, deliver_input, "end");
    if (sce_keyed_pool_find(&pool, (const uint8_t *)"a", 1u, &slot)) {
        fprintf(stderr, "FAIL: find: an instance that ended was found\n");
        failures++;
    }
    sce_keyed_pool_close(&pool);

    const sce_keyed_pool_plan_t one = {SCE_KEYED_POOL_KEY_ONE, 0u, 1u};
    if (sce_keyed_pool_over(&pool, one, slots, 1u, NULL, 0u, &counting_ops, &host) != SCE_KEYED_POOL_LENT) {
        fprintf(stderr, "FAIL: find: a pool of one instance needs no room for a key\n");
        return failures + 1;
    }
    (void)sce_keyed_pool_deliver(&pool, NULL, 0u, deliver_input, "hit");
    if (!sce_keyed_pool_find(&pool, (const uint8_t *)"any", 3u, &slot) || slot != 0u) {
        fprintf(stderr, "FAIL: find: the one instance is not found by any key\n");
        failures++;
    }
    sce_keyed_pool_close(&pool);
    return failures + host.breaches;
}

int main(void) {
    int failures = 0;

    char *table = read_table(SCE_KEYED_POOL_TABLE);
    if (table == NULL) {
        fprintf(stderr, "FAIL: cannot read %s\n", SCE_KEYED_POOL_TABLE);
        return 1;
    }
    if (number_of(sce_payload_skip_space(table), "key_room") != KEY_ROOM) {
        fprintf(stderr, "FAIL: the table's key_room is not the %d this test lends\n", (int)KEY_ROOM);
        failures++;
    }
    free(table);

    const int cases = walk_table(SCE_KEYED_POOL_TABLE, run_case, &failures);
    // A floor, not an equality: adding a case must not have to touch it, but a
    // table that stopped being read must not pass either.
    if (cases < MIN_CASES) {
        fprintf(stderr, "FAIL: the table produced only %d case(s)\n", cases);
        failures++;
    }
    failures += find_reads_the_key_as_deliver_does();

    if (failures != 0) {
        fprintf(stderr, "%d failure(s)\n", failures);
        return 1;
    }
    printf("keyed pool: %d cases of the shared table and the reading of a key, all kept\n", cases);
    return 0;
}
