// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The stack a C11 machine takes to process one event, each row of the link it
// imports at a time, measured by painting and held to a bound of the
// machine's (docs/adr/0111, amendment of 2026-12-09, "the stack one event
// takes, measured"), as the Rust machine's is
// (`backends/rust/forge-conformance/tests/one_event_stays_within_its_stack_bound.rs`).
//
// One event is processed by one of two calls of the host's: the pump's call
// that hands a frame's row on under the drive (`_receive_<link>`), the event
// processed within it, and the step that takes an event posted before it
// (`_post_<link>`). Each call runs alone on a thread whose stack is a room of
// this program's, painted whole with a known byte before the thread starts;
// after it ends, the deepest byte that is no longer that byte is the call's
// high-water mark. The same is measured of a thread that calls nothing, the
// thread's own start, its thread-local storage and its descriptor, which
// glibc places in the room, and the call is said to take what it wrote past
// that. Each row's two calls are measured, every measure is printed, and the
// deepest is held to the bound.
//
// Each bound is the row of the lane `c11` and the machine in the table checked
// in at tests/forge/conformance/stack_bounds.json, whose path is the first
// argument, and which the Rust lane reads its own rows of; nothing of the
// environment moves it. Each machine's part prints the row its measure makes
// after the mark ROW_MARK, whatever its verdict, once every check of its run
// passed: a record reads it from the output of the run
// (`the_rows_the_runs_printed_are_recorded_in_the_table` of the Rust lane).
// A machine the table has no row of fails.
//
// Fixtures: tests/forge/conformance/link_events/link_events_carrier.scxml,
// link_events_copier.scxml and stream_peer_server.scxml, generated at build
// time by `sce_generate_static_integration_c_test(...)` in
// `backends/c/tests/CMakeLists.txt`, beside the links they import, the codecs
// those read and the receive pool of the first, with an inbox of eight inputs.

#define _POSIX_C_SOURCE 200809L

#include <pthread.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#include "../require_started.h"
#include "link_events_carried_over.h"
#include "link_events_carrier_sm.h"
#include "link_events_copier_sm.h"
#include "stream_peer_server_sm.h"

static int failures = 0;

#define CHECK(cond, what)                                                                                              \
    do {                                                                                                               \
        if (!(cond)) {                                                                                                 \
            ++failures;                                                                                                \
            fprintf(stderr, "FAIL %s:%d %s\n", __FILE__, __LINE__, what);                                              \
        }                                                                                                              \
    } while (0)

/* The seam of sce/contract.h, which the deployment defines: the reports of each
   kind, counted. */
static unsigned reports[4];

void _sce_contract_violation(sce_contract_report_t report, size_t index) {
    (void)index;
    ++reports[report];
}

/* The room a measured call's thread runs on: far past any bound here, so a
   machine past its bound is measured at what it takes. */
#define STACK_ROOM ((size_t)8u * 1024u * 1024u)
#define PAINT 0xA5u

static _Alignas(65536) unsigned char stack_room[STACK_ROOM];

typedef void (*measured_fn)(void *ctx);

typedef struct {
    measured_fn call;
    void *ctx;
} measured_t;

static void *run_measured(void *arg) {
    const measured_t *measured = (const measured_t *)arg;
    measured->call(measured->ctx);
    return NULL;
}

/* How many bytes of the room, from its top down, the thread that ran `call`
   wrote: STACK_ROOM where it wrote the deepest byte, so that it may have gone
   further; SIZE_MAX where no thread ran. */
static size_t stack_written(measured_fn call, void *ctx) {
    pthread_attr_t attr;
    pthread_t thread;
    measured_t measured;
    size_t at = 0u;
    measured.call = call;
    measured.ctx = ctx;
    memset(stack_room, PAINT, sizeof(stack_room));
    if (pthread_attr_init(&attr) != 0) {
        return SIZE_MAX;
    }
    if (pthread_attr_setstack(&attr, stack_room, sizeof(stack_room)) != 0 ||
        pthread_create(&thread, &attr, run_measured, &measured) != 0) {
        (void)pthread_attr_destroy(&attr);
        return SIZE_MAX;
    }
    (void)pthread_join(thread, NULL);
    (void)pthread_attr_destroy(&attr);
    while (at < sizeof(stack_room) && stack_room[at] == PAINT) {
        ++at;
    }
    return sizeof(stack_room) - at;
}

static void nothing(void *ctx) {
    (void)ctx;
}

/* What a thread that calls nothing writes of the room. */
static size_t baseline;

/* The bytes one measured call takes past what a thread that calls nothing
   writes; SIZE_MAX where it could not be measured. */
static size_t high_water(measured_fn call, void *ctx) {
    const size_t written = stack_written(call, ctx);
    if (written == SIZE_MAX || written == STACK_ROOM) {
        return SIZE_MAX;
    }
    return written > baseline ? written - baseline : 0u;
}

/* The table of bounds, read whole from the path the first argument names
   (`tests/forge/conformance/stack_bounds.json`); NULL where it was not read. */
static char *table_text;

/* The lane this test measures, as the table names it. */
#define LANE "c11"

/* The margin a row this test prints is measured with, in percent of the
   measure. */
#define MARGIN_PERCENT 25u

/* What the line of a row this test prints starts with, as the Rust lane's
   starts: a record reads the row after it. */
#define ROW_MARK "stack-bound row: "

static char *read_table(const char *path) {
    FILE *in = fopen(path, "rb");
    char *text = NULL;
    long len = -1;
    if (in == NULL) {
        return NULL;
    }
    if (fseek(in, 0, SEEK_END) == 0) {
        len = ftell(in);
    }
    if (len >= 0 && fseek(in, 0, SEEK_SET) == 0) {
        text = malloc((size_t)len + 1u);
        if (text != NULL && fread(text, 1u, (size_t)len, in) == (size_t)len) {
            text[len] = '\0';
        } else {
            free(text);
            text = NULL;
        }
    }
    (void)fclose(in);
    return text;
}

static const char *skip_space(const char *at, const char *end) {
    while (at < end && (*at == ' ' || *at == '\t' || *at == '\n' || *at == '\r')) {
        ++at;
    }
    return at;
}

/* Where the value of the member `key` of the object from `from` to `end`
   starts; NULL where it has none. Of the table's shape alone, which the Rust
   lane's check of the table holds it to: no text of it holds a quote, a brace
   or a bracket, and no row holds an object or a list. */
static const char *member(const char *from, const char *end, const char *key) {
    const size_t len = strlen(key);
    for (const char *at = from; at + len + 2u <= end; ++at) {
        if (at[0] == '"' && strncmp(at + 1, key, len) == 0 && at[len + 1u] == '"') {
            const char *value = skip_space(at + len + 2u, end);
            if (value < end && *value == ':') {
                return skip_space(value + 1, end);
            }
        }
    }
    return NULL;
}

/* Whether the value at `value` is the text `want`. */
static bool is_text(const char *value, const char *end, const char *want) {
    const size_t len = strlen(want);
    return value != NULL && value + len + 2u <= end && value[0] == '"' && strncmp(value + 1, want, len) == 0 &&
           value[len + 1u] == '"';
}

typedef enum { ROW_FOUND, ROW_ABSENT, TABLE_UNREAD } row_t;

/* The bound of `machine` in this lane, and whether its row is unmeasured. */
static row_t row_of(const char *machine, size_t *bound, bool *unmeasured) {
    const char *end;
    const char *at;
    if (table_text == NULL) {
        return TABLE_UNREAD;
    }
    end = table_text + strlen(table_text);
    at = member(table_text, end, "bounds");
    if (at == NULL || *at != '[') {
        return TABLE_UNREAD;
    }
    for (;;) {
        const char *row = at;
        const char *close;
        while (row < end && *row != '{' && *row != ']') {
            ++row;
        }
        if (row >= end) {
            return TABLE_UNREAD;
        }
        if (*row == ']') {
            return ROW_ABSENT;
        }
        close = memchr(row, '}', (size_t)(end - row));
        if (close == NULL) {
            return TABLE_UNREAD;
        }
        if (is_text(member(row, close, "lane"), close, LANE) &&
            is_text(member(row, close, "machine"), close, machine)) {
            const char *value = member(row, close, "bound_bytes");
            char *stop = NULL;
            unsigned long long stated;
            if (value == NULL) {
                return TABLE_UNREAD;
            }
            stated = strtoull(value, &stop, 10);
            if (stop == value || stated == 0u) {
                return TABLE_UNREAD;
            }
            *bound = (size_t)stated;
            *unmeasured = is_text(member(row, close, "status"), close, "unmeasured");
            return ROW_FOUND;
        }
        at = close + 1;
    }
}

/* The bound of a row measured at `measured` bytes: the measure with its
   margin, rounded up to a KiB, as the Rust lane's check of the table has it. */
static size_t bound_with_margin(size_t measured) {
    const size_t with = (measured * (100u + MARGIN_PERCENT) + 99u) / 100u;
    return (with + 1023u) / 1024u * 1024u;
}

/* Print the row of `machine` in this lane that a measure of `bytes` taken
   today makes, as the table writes it, after ROW_MARK. */
static void print_row(const char *machine, size_t bytes) {
    char today[16] = "YYYY-MM-DD";
    const time_t now = time(NULL);
    struct tm civil;
    if (now != (time_t)-1 && gmtime_r(&now, &civil) != NULL) {
        (void)strftime(today, sizeof(today), "%Y-%m-%d", &civil);
    }
    printf(ROW_MARK "{\"lane\": \"%s\", \"machine\": \"%s\", \"bound_bytes\": %zu, \"status\": \"measured\", "
                    "\"measured_bytes\": %zu, \"measured_on\": \"%s\", \"margin_percent\": %u}\n",
           LANE, machine, bound_with_margin(bytes), bytes, today, MARGIN_PERCENT);
}

/* The deepest measure of a machine so far, and which call it was. */
typedef struct {
    const char *machine;
    size_t deepest;
    char what[64];
} deepest_t;

static void measured(deepest_t *deepest, const char *what, size_t bytes) {
    if (bytes == SIZE_MAX) {
        fprintf(stderr, "FAIL %s: %s was not measured, or wrote past the room\n", deepest->machine, what);
        ++failures;
        return;
    }
    printf("%s: %s: %zu bytes of stack\n", deepest->machine, what, bytes);
    if (bytes >= deepest->deepest) {
        deepest->deepest = bytes;
        (void)snprintf(deepest->what, sizeof(deepest->what), "%s", what);
    }
}

/* Print the row the deepest measure of a machine makes, and hold that measure
   to the bound the table gives it: a machine the table has no row of fails.
   `checked` says every check of the machine's run passed; where one failed,
   its measures are not of calls that did what a host calls them for, and no
   row is printed. */
static void held_to_its_bound(const deepest_t *deepest, bool checked) {
    size_t bound = 0u;
    bool unmeasured = false;
    if (!checked) {
        fprintf(stderr, "%s: a check of its run failed, so its measure makes no row\n", deepest->machine);
        return;
    }
    print_row(deepest->machine, deepest->deepest);
    switch (row_of(deepest->machine, &bound, &unmeasured)) {
    case TABLE_UNREAD:
        fprintf(stderr, "FAIL the table of bounds was not read, or holds no bound of %s %s\n", LANE, deepest->machine);
        ++failures;
        return;
    case ROW_ABSENT:
        fprintf(stderr,
                "FAIL the table of bounds has no row of %s %s, whose deepest event, %s, takes %zu bytes; record the "
                "row printed\n",
                LANE, deepest->machine, deepest->what, deepest->deepest);
        ++failures;
        return;
    case ROW_FOUND:
        break;
    }
    printf("%s: the deepest event, %s, takes %zu bytes, of a bound of %zu\n", deepest->machine, deepest->what,
           deepest->deepest, bound);
    if (unmeasured) {
        printf("%s: its row is unmeasured; record the row printed\n", deepest->machine);
    }
    if (deepest->deepest > bound) {
        fprintf(stderr,
                "FAIL %s: %s takes %zu bytes of stack, past the bound of %zu bytes the table gives it; the row "
                "printed is its measure\n",
                deepest->machine, deepest->what, deepest->deepest, bound);
        ++failures;
    }
}

/* A driver whose world hands the bytes of one stream on in pieces of `piece`
   bytes, or writes them where a receive pool's slot is. */
typedef struct {
    const uint8_t *bytes;
    size_t len;
    size_t at;
    size_t piece;
} stream_t;

static bool stream_rx(void *self, sce_forge_link_rx_frame_t *out) {
    stream_t *stream = (stream_t *)self;
    size_t left;
    if (stream->at >= stream->len) {
        return false;
    }
    left = stream->len - stream->at;
    out->data = stream->bytes + stream->at;
    out->len = left < stream->piece ? left : stream->piece;
    stream->at += out->len;
    return true;
}

static sce_forge_link_status_t stream_tx(void *self, sce_forge_link_tx_frame_t frame) {
    (void)self;
    (void)frame;
    return SCE_FORGE_LINK_OK;
}

static void stream_poll(void *self, uint32_t deadline_us) {
    (void)self;
    (void)deadline_us;
}

static const sce_forge_link_ops_t STREAM_OPS = {stream_rx, stream_tx, stream_poll};

static sce_forge_link_t stream_on(stream_t *stream) {
    sce_forge_link_t driver;
    driver.ops = &STREAM_OPS;
    driver.self = stream;
    return driver;
}

static bool stream_fill(void *self, uint8_t *room, size_t room_len, size_t *len) {
    stream_t *stream = (stream_t *)self;
    size_t left = stream->len - stream->at;
    size_t taken = left < stream->piece ? left : stream->piece;
    if (left == 0u) {
        return false;
    }
    if (taken > room_len) {
        taken = room_len;
    }
    memcpy(room, stream->bytes + stream->at, taken);
    stream->at += taken;
    *len = taken;
    return true;
}

/* `stream` over the `len` bytes of `bytes`, from their start. */
static void stream_over(stream_t *stream, const uint8_t *bytes, size_t len) {
    stream->bytes = bytes;
    stream->len = len;
    stream->at = 0u;
    stream->piece = 16u * 1024u;
}

#define HEADER_LEN 8u

/* A frame of both links into `out`: the version and its inverse, `type`, the
   length of the payload, big-endian, and the `len` bytes of `payload`.
   Returns its length. */
static size_t frame_of(uint8_t *out, uint16_t type, const uint8_t *payload, size_t len) {
    out[0] = 0x5A;
    out[1] = 0xA5;
    out[2] = (uint8_t)(type >> 8);
    out[3] = (uint8_t)(type & 0xFFu);
    out[4] = (uint8_t)((uint32_t)len >> 24);
    out[5] = (uint8_t)((uint32_t)len >> 16);
    out[6] = (uint8_t)((uint32_t)len >> 8);
    out[7] = (uint8_t)((uint32_t)len & 0xFFu);
    if (len != 0u) {
        memcpy(&out[HEADER_LEN], payload, len);
    }
    return HEADER_LEN + len;
}

/* Two addresses and `len` bytes after them into `out`. Returns its length. */
static size_t addressed(uint8_t *out, size_t len) {
    out[0] = 0x0E;
    out[1] = 0x80;
    out[2] = 0x07;
    out[3] = 0xE0;
    for (size_t at = 0u; at < len; ++at) {
        out[4u + at] = (uint8_t)(at % 251u);
    }
    return 4u + len;
}

/* One frame of a row, by the row's event. */
typedef struct {
    const char *row;
    uint16_t type;
    const uint8_t *payload;
    size_t len;
} row_frame_t;

/* ---- link_events_carrier ---- */

#define SLOTS 4u
#define SLOT_LEN 4128u
#define CARRIED_DATA 1000u

static const sce_link_opened_t CARRIED = {SLOT_LEN, SLOT_LEN, true, true};

static link_events_carrier_t carrier;
static _Alignas(32) uint8_t arena[SLOTS * SLOT_LEN];
static link_events_rx_pool_over_t pool;

/* What the host of `link_events_carrier` was handed: the length of each byte
   string. */
typedef struct {
    size_t can[4];
    unsigned cans;
    size_t data[4];
    unsigned datas;
} carrier_host_t;

static void on_put_can(void *user_data, uint16_t can_id, const uint8_t *frame, size_t frame_len) {
    carrier_host_t *host = (carrier_host_t *)user_data;
    (void)can_id;
    (void)frame;
    if (host->cans < 4u) {
        host->can[host->cans] = frame_len;
    }
    ++host->cans;
}

static void on_forward(void *context, uint16_t source, uint16_t target, const uint8_t *user_data,
                       size_t user_data_len) {
    carrier_host_t *host = (carrier_host_t *)context;
    (void)source;
    (void)target;
    (void)user_data;
    if (host->datas < 4u) {
        host->data[host->datas] = user_data_len;
    }
    ++host->datas;
}

/* What the rows of `link_events_carried` were handed to: the machine and the
   instance, how many the machine processed or its inbox took, and how many
   the pump refused. */
typedef struct {
    sce_slot_index_t instance;
    unsigned processed;
    unsigned taken;
    unsigned refused;
} carried_t;

static void receive_carried(void *ctx, sce_slot_index_t frame, const link_events_carried_received_t *received,
                            const link_events_carried_head_t *header) {
    carried_t *carried = (carried_t *)ctx;
    (void)frame;
    if (link_events_carrier_receive_carried(&carrier, carried->instance, received, header)) {
        ++carried->processed;
    }
}

static void post_carried(void *ctx, sce_slot_index_t frame, const link_events_carried_received_t *received,
                         const link_events_carried_head_t *header) {
    carried_t *carried = (carried_t *)ctx;
    if (link_events_carrier_post_carried(&carrier, carried->instance, frame, received, header) == SCE_LINK_POST_TAKEN) {
        ++carried->taken;
    }
}

static void refused_carried(void *ctx, const link_events_carried_refusal_t *refusal) {
    (void)refusal;
    ++((carried_t *)ctx)->refused;
}

/* One pump's call of the carried link over a stream of one frame, each event
   handed to `inject`. */
typedef struct {
    stream_t stream;
    link_events_carried_inject_over_fn inject;
    carried_t *carried;
    size_t raised;
} carried_pump_t;

static void pump_carried(void *ctx) {
    carried_pump_t *pump = (carried_pump_t *)ctx;
    link_events_carried_link_t link;
    link_events_carried_link_init(&link, stream_on(&pump->stream));
    pump->raised =
        link_events_carried_link_pump_over(&link, &pool, stream_fill, 0, pump->inject, refused_carried, pump->carried);
    link_events_carried_link_close_over(&link, &pool);
}

static void step_carrier(void *ctx) {
    (void)ctx;
    link_events_carrier_step(&carrier);
}

static void every_event_of_the_carrier_stays_within_its_stack_bound(void) {
    static const uint8_t ASKED[] = {9, 9, 9};
    static const uint8_t CAN[] = {0x07, 0xE0, 0x02, 0x10, 0x01};
    static uint8_t data[4u + CARRIED_DATA];
    static uint8_t bytes[HEADER_LEN + sizeof(data)];
    static carrier_host_t host;
    const size_t data_len = addressed(data, CARRIED_DATA);
    const row_frame_t rows[] = {
        {"carried.alive", 1u, NULL, 0u},
        {"carried.asked", 2u, ASKED, sizeof(ASKED)},
        {"carried.can", 3u, CAN, sizeof(CAN)},
        {"carried.data", 4u, data, data_len},
    };
    link_events_carrier_actions_t actions;
    carried_t carried;
    deepest_t deepest;
    const int failures_before = failures;
    memset(&host, 0, sizeof(host));
    memset(&actions, 0, sizeof(actions));
    memset(&carried, 0, sizeof(carried));
    memset(&deepest, 0, sizeof(deepest));
    deepest.machine = "link_events_carrier";
    actions.realization = SCE_ACTION_PERFORMS;
    actions.put_can = on_put_can;
    actions.forward = on_forward;
    actions.user_data = &host;

    CHECK(link_events_rx_pool_init_over(&pool, arena, sizeof(arena), SLOTS, SLOT_LEN), "four slots of 4128 bytes");
    REQUIRE_STARTED(link_events_carrier_init_with_actions(&carrier, &actions), LINK_EVENTS_CARRIER_START_OK);
    link_events_carrier_register_link_frames_carried(&carrier, &pool);
    link_events_carrier_run(&carrier);
    carried.instance = sce_slot_index_none();
    CHECK(link_events_carrier_open_link_carried(&carrier, &CARRIED, &carried.instance) == SCE_LINK_OPENED,
          "the table holds a first instance");

    for (size_t at = 0u; at < sizeof(rows) / sizeof(rows[0]); ++at) {
        const size_t len = frame_of(bytes, rows[at].type, rows[at].payload, rows[at].len);
        char what[64];
        carried_pump_t pump;

        /* Under the drive: the pump's call that hands the row on, its event
           processed within it. */
        memset(&pump, 0, sizeof(pump));
        stream_over(&pump.stream, bytes, len);
        pump.inject = receive_carried;
        pump.carried = &carried;
        (void)snprintf(what, sizeof(what), "%s under the drive", rows[at].row);
        measured(&deepest, what, high_water(pump_carried, &pump));
        CHECK(pump.raised == 1u, "one frame, one row, under the drive");

        /* Off it: the step that takes the event posted before it. */
        memset(&pump, 0, sizeof(pump));
        stream_over(&pump.stream, bytes, len);
        pump.inject = post_carried;
        pump.carried = &carried;
        pump_carried(&pump);
        CHECK(pump.raised == 1u, "one frame, one row, posted");
        (void)snprintf(what, sizeof(what), "%s posted, taken by a step", rows[at].row);
        measured(&deepest, what, high_water(step_carrier, NULL));
    }

    /* Each event was processed, each way: the measures are of calls that did
       what a host calls them for. */
    CHECK(carried.processed == 4u && carried.taken == 4u && carried.refused == 0u, "every row handed on, each way");
    CHECK(link_events_carrier_get_alive(&carrier) == 2u && link_events_carrier_get_asked(&carrier) == 2u &&
              link_events_carrier_get_stated(&carrier) == 3u,
          "the rows that carry the header alone, each way");
    CHECK(host.cans == 2u && host.can[0] == 3u && host.can[1] == 3u, "the short frame behind its identifier, each way");
    CHECK(host.datas == 2u && host.data[0] == CARRIED_DATA && host.data[1] == CARRIED_DATA, "the user data, each way");
    CHECK(link_events_carrier_discarded_external_events(&carrier) == 0u, "a transition took each event");
    CHECK(link_events_rx_pool_over_free_count(&pool) == SLOTS, "every slot is back with the pool");
    held_to_its_bound(&deepest, failures == failures_before);
    link_events_carrier_destroy(&carrier);
}

/* ---- stream_peer_server ---- */

#define BODY 262140u
#define PEER_FRAME (HEADER_LEN + 4u + BODY)

static const sce_link_opened_t PEER = {PEER_FRAME, PEER_FRAME, true, true};

static stream_peer_server_t server;
static stream_peer_link_link_t peer_link;
static uint8_t peer_slot[PEER_FRAME];

/* What the host of `stream_peer_server` was handed: the length of each byte
   string. */
typedef struct {
    size_t segment[4];
    unsigned segments;
    size_t body[4];
    unsigned bodies;
} server_host_t;

static void on_segment(void *user_data, uint16_t id, const uint8_t *segment, size_t segment_len) {
    server_host_t *host = (server_host_t *)user_data;
    (void)id;
    (void)segment;
    if (host->segments < 4u) {
        host->segment[host->segments] = segment_len;
    }
    ++host->segments;
}

static void on_request(void *user_data, const uint8_t *body, size_t body_len, bool functional) {
    server_host_t *host = (server_host_t *)user_data;
    (void)body;
    (void)functional;
    if (host->bodies < 4u) {
        host->body[host->bodies] = body_len;
    }
    ++host->bodies;
}

/* What the rows of `stream_peer_link` were handed to. */
typedef struct {
    sce_slot_index_t instance;
    unsigned processed;
    unsigned taken;
    unsigned refused;
} peer_t;

static void receive_peer(void *ctx, const stream_peer_link_received_t *received, const stream_peer_header_t *header) {
    peer_t *peer = (peer_t *)ctx;
    if (stream_peer_server_receive_peer(&server, peer->instance, received, header)) {
        ++peer->processed;
    }
}

static void post_peer(void *ctx, const stream_peer_link_received_t *received, const stream_peer_header_t *header) {
    peer_t *peer = (peer_t *)ctx;
    if (stream_peer_server_post_peer(&server, peer->instance, received, header) == SCE_LINK_POST_TAKEN) {
        ++peer->taken;
    }
}

static void refused_peer(void *ctx, const stream_peer_link_refusal_t *refusal) {
    (void)refusal;
    ++((peer_t *)ctx)->refused;
}

/* One pump's call of the peer's link over a stream of one frame, each event
   handed to `inject`. */
typedef struct {
    stream_t stream;
    stream_peer_link_inject_fn inject;
    peer_t *peer;
    size_t raised;
} peer_pump_t;

static void pump_peer(void *ctx) {
    peer_pump_t *pump = (peer_pump_t *)ctx;
    stream_peer_link_link_init(&peer_link, stream_on(&pump->stream));
    pump->raised = stream_peer_link_link_pump(&peer_link, peer_slot, sizeof(peer_slot), 0u, pump->inject, refused_peer,
                                              pump->peer);
}

static void step_server(void *ctx) {
    (void)ctx;
    stream_peer_server_step(&server);
}

static void every_event_of_the_stream_peer_server_stays_within_its_stack_bound(void) {
    static const uint8_t SHORT[] = {0x01, 0x23, 0xAA, 0xBB, 0xCC};
    static const uint8_t OTHER[] = {0x42};
    static uint8_t bulk[4u + BODY];
    static uint8_t bytes[PEER_FRAME];
    static server_host_t host;
    const size_t bulk_len = addressed(bulk, BODY);
    const row_frame_t rows[] = {
        {"peer.keepalive", 1u, NULL, 0u},
        {"peer.short", 2u, SHORT, sizeof(SHORT)},
        {"peer.bulk", 3u, bulk, bulk_len},
        {"peer.other", 9u, OTHER, sizeof(OTHER)},
    };
    stream_peer_server_actions_t actions;
    peer_t peer;
    deepest_t deepest;
    const int failures_before = failures;
    memset(&host, 0, sizeof(host));
    memset(&actions, 0, sizeof(actions));
    memset(&peer, 0, sizeof(peer));
    memset(&deepest, 0, sizeof(deepest));
    deepest.machine = "stream_peer_server";
    actions.realization = SCE_ACTION_PERFORMS;
    actions.segment = on_segment;
    actions.request = on_request;
    actions.user_data = &host;

    REQUIRE_STARTED(stream_peer_server_init_with_actions(&server, &actions), STREAM_PEER_SERVER_START_OK);
    stream_peer_server_run(&server);
    peer.instance = sce_slot_index_none();
    CHECK(stream_peer_server_open_link_peer(&server, &PEER, &peer.instance) == SCE_LINK_OPENED,
          "the table holds a first instance");
    /* The machine claims the instance its host opened. */
    stream_peer_server_step(&server);

    for (size_t at = 0u; at < sizeof(rows) / sizeof(rows[0]); ++at) {
        const size_t len = frame_of(bytes, rows[at].type, rows[at].payload, rows[at].len);
        char what[64];
        peer_pump_t pump;

        memset(&pump, 0, sizeof(pump));
        stream_over(&pump.stream, bytes, len);
        pump.inject = receive_peer;
        pump.peer = &peer;
        (void)snprintf(what, sizeof(what), "%s under the drive", rows[at].row);
        measured(&deepest, what, high_water(pump_peer, &pump));
        CHECK(pump.raised == 1u, "one frame, one row, under the drive");

        memset(&pump, 0, sizeof(pump));
        stream_over(&pump.stream, bytes, len);
        pump.inject = post_peer;
        pump.peer = &peer;
        pump_peer(&pump);
        CHECK(pump.raised == 1u, "one frame, one row, posted");
        (void)snprintf(what, sizeof(what), "%s posted, taken by a step", rows[at].row);
        measured(&deepest, what, high_water(step_server, NULL));
    }

    CHECK(peer.processed == 4u && peer.taken == 4u && peer.refused == 0u, "every row handed on, each way");
    CHECK(host.segments == 2u && host.segment[0] == 3u && host.segment[1] == 3u, "the segment behind its id, each way");
    CHECK(host.bodies == 2u && host.body[0] == BODY && host.body[1] == BODY, "the body at its whole bound, each way");
    held_to_its_bound(&deepest, failures == failures_before);
    stream_peer_server_destroy(&server);
}

/* ---- link_events_copier ---- */

/* The bound of the user data of `link_events_carried_data`, which
   `link_events_copier` is sent whole. */
#define USER_DATA 262140u
#define COPIED_FRAME (HEADER_LEN + 4u + USER_DATA)

static const sce_link_opened_t COPIED = {COPIED_FRAME, COPIED_FRAME, true, true};

static link_events_copier_t copier;
static link_events_copied_link_t copied_link;
static uint8_t copied_room[COPIED_FRAME];

/* What the host of `link_events_copier` was handed: the length of each byte
   string. */
typedef struct {
    size_t can[4];
    unsigned cans;
    size_t data[4];
    unsigned datas;
    size_t kept[4];
    unsigned keeps;
} copier_host_t;

static void on_copier_put_can(void *user_data, uint16_t can_id, const uint8_t *frame, size_t frame_len) {
    copier_host_t *host = (copier_host_t *)user_data;
    (void)can_id;
    (void)frame;
    if (host->cans < 4u) {
        host->can[host->cans] = frame_len;
    }
    ++host->cans;
}

static void on_copier_forward(void *context, uint16_t source, uint16_t target, const uint8_t *user_data,
                              size_t user_data_len) {
    copier_host_t *host = (copier_host_t *)context;
    (void)source;
    (void)target;
    (void)user_data;
    if (host->datas < 4u) {
        host->data[host->datas] = user_data_len;
    }
    ++host->datas;
}

static void on_copier_keep(void *user_data, const uint8_t *kept, size_t kept_len) {
    copier_host_t *host = (copier_host_t *)user_data;
    (void)kept;
    if (host->keeps < 4u) {
        host->kept[host->keeps] = kept_len;
    }
    ++host->keeps;
}

/* What the rows of `link_events_copied` were handed to. */
typedef struct {
    sce_slot_index_t instance;
    unsigned processed;
    unsigned taken;
    unsigned refused;
} copied_t;

static void receive_copied(void *ctx, const link_events_copied_received_t *received,
                           const link_events_carried_head_t *header) {
    copied_t *copied = (copied_t *)ctx;
    if (link_events_copier_receive_copied(&copier, copied->instance, received, header)) {
        ++copied->processed;
    }
}

static void post_copied(void *ctx, const link_events_copied_received_t *received,
                        const link_events_carried_head_t *header) {
    copied_t *copied = (copied_t *)ctx;
    if (link_events_copier_post_copied(&copier, copied->instance, received, header) == SCE_LINK_POST_TAKEN) {
        ++copied->taken;
    }
}

static void refused_copied(void *ctx, const link_events_copied_refusal_t *refusal) {
    (void)refusal;
    ++((copied_t *)ctx)->refused;
}

/* One pump's call of the copied link over a stream of one frame, each event
   handed to `inject`. */
typedef struct {
    stream_t stream;
    link_events_copied_inject_fn inject;
    copied_t *copied;
    size_t raised;
} copied_pump_t;

static void pump_copied(void *ctx) {
    copied_pump_t *pump = (copied_pump_t *)ctx;
    link_events_copied_link_init(&copied_link, stream_on(&pump->stream));
    pump->raised = link_events_copied_link_pump(&copied_link, copied_room, sizeof(copied_room), 0u, pump->inject,
                                                refused_copied, pump->copied);
}

static void step_copier(void *ctx) {
    (void)ctx;
    link_events_copier_step(&copier);
}

static void every_event_of_the_copier_stays_within_its_stack_bound(void) {
    static const uint8_t ASKED[] = {9, 9, 9};
    static const uint8_t CAN[] = {0x07, 0xE0, 0x02, 0x10, 0x01};
    static uint8_t data[4u + USER_DATA];
    static uint8_t bytes[COPIED_FRAME];
    static copier_host_t host;
    const size_t data_len = addressed(data, USER_DATA);
    const row_frame_t rows[] = {
        {"copied.alive", 1u, NULL, 0u},
        {"copied.asked", 2u, ASKED, sizeof(ASKED)},
        {"copied.can", 3u, CAN, sizeof(CAN)},
        {"copied.data", 4u, data, data_len},
    };
    link_events_copier_actions_t actions;
    copied_t copied;
    deepest_t deepest;
    const int failures_before = failures;
    memset(&host, 0, sizeof(host));
    memset(&actions, 0, sizeof(actions));
    memset(&copied, 0, sizeof(copied));
    memset(&deepest, 0, sizeof(deepest));
    deepest.machine = "link_events_copier";
    actions.realization = SCE_ACTION_PERFORMS;
    actions.put_can = on_copier_put_can;
    actions.forward = on_copier_forward;
    actions.keep = on_copier_keep;
    actions.user_data = &host;

    REQUIRE_STARTED(link_events_copier_init_with_actions(&copier, &actions), LINK_EVENTS_COPIER_START_OK);
    link_events_copier_run(&copier);
    copied.instance = sce_slot_index_none();
    CHECK(link_events_copier_open_link_copied(&copier, &COPIED, &copied.instance) == SCE_LINK_OPENED,
          "the table holds a first instance");

    for (size_t at = 0u; at < sizeof(rows) / sizeof(rows[0]); ++at) {
        const size_t len = frame_of(bytes, rows[at].type, rows[at].payload, rows[at].len);
        char what[64];
        copied_pump_t pump;

        memset(&pump, 0, sizeof(pump));
        stream_over(&pump.stream, bytes, len);
        pump.inject = receive_copied;
        pump.copied = &copied;
        (void)snprintf(what, sizeof(what), "%s under the drive", rows[at].row);
        measured(&deepest, what, high_water(pump_copied, &pump));
        CHECK(pump.raised == 1u, "one frame, one row, under the drive");

        memset(&pump, 0, sizeof(pump));
        stream_over(&pump.stream, bytes, len);
        pump.inject = post_copied;
        pump.copied = &copied;
        pump_copied(&pump);
        CHECK(pump.raised == 1u, "one frame, one row, posted");
        (void)snprintf(what, sizeof(what), "%s posted, taken by a step", rows[at].row);
        measured(&deepest, what, high_water(step_copier, NULL));
    }

    CHECK(copied.processed == 4u && copied.taken == 4u && copied.refused == 0u, "every row handed on, each way");
    CHECK(link_events_copier_get_alive(&copier) == 2u && link_events_copier_get_asked(&copier) == 2u &&
              link_events_copier_get_stated(&copier) == 3u,
          "the rows that carry the header alone, each way");
    CHECK(host.cans == 2u && host.can[0] == 3u && host.can[1] == 3u, "the short frame behind its identifier, each way");
    CHECK(host.datas == 2u && host.data[0] == USER_DATA && host.data[1] == USER_DATA,
          "the user data at its whole bound, each way");
    CHECK(host.keeps == 2u && host.kept[0] == USER_DATA && host.kept[1] == USER_DATA,
          "the variable keeps the user data whole, each way");
    CHECK(link_events_copier_discarded_external_events(&copier) == 0u, "a transition took each event");
    held_to_its_bound(&deepest, failures == failures_before);
    link_events_copier_destroy(&copier);
}

int main(int argc, char **argv) {
    table_text = argc > 1 ? read_table(argv[1]) : NULL;
    CHECK(table_text != NULL, "the table of bounds is read from the path the first argument names");
    baseline = stack_written(nothing, NULL);
    CHECK(baseline != SIZE_MAX && baseline < STACK_ROOM, "a thread runs on the painted room");
    printf("a thread that calls nothing writes %zu bytes of the room\n", baseline);
    every_event_of_the_carrier_stays_within_its_stack_bound();
    every_event_of_the_copier_stays_within_its_stack_bound();
    every_event_of_the_stream_peer_server_stays_within_its_stack_bound();
    free(table_text);
    if (failures != 0) {
        fprintf(stderr, "%d check(s) failed\n", failures);
        return 1;
    }
    printf("one event stays within its stack bound: every check passed\n");
    return 0;
}
