// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A C11 machine talks to itself over a wire that brings back what it sends
// (docs/adr/0111, D2 and D3, order step 5), as the Rust machine does
// (`backends/rust/forge-conformance/tests/forge_link_loopback.rs`).
//
// `link_events_talker` imports the link `link_events_talked` as `talked`. It
// sends a turn over the first instance its host opens with
// `<send type="sce:link">`, and answers each turn a row of the link raises with
// one fewer left, until none is. The host here stands the instances on wires
// that carry what one sends to where one reads, so the frame the send's codec
// encodes is the frame the link's framer and the row's codec decode, and the
// receive coupling and the send hold each other end to end:
//
//   - off the drive, over one instance whose wire loops back: each pump posts
//     the events of the frame the step before sent, and the machine takes them
//     at its next step;
//   - under the drive, over a pair of instances whose wires cross: the pump of
//     the instance the machine hears on hands each event on to be processed
//     within its call, the answer goes out over the instance the machine speaks
//     over, and the pump reads it before it returns, so the whole conversation
//     runs within one call. A pair, since a host inside a pump of an instance
//     answers a send over that same instance as backpressure
//     (test_a_machine_sends_over_the_links_it_imports.c).
//
// The link receives into its receive pool, `link_events_rx_pool`
// (docs/adr/0111, D2 and D4, amendment of 2026-12-08, order step (d)): each
// instance the machine hears on is pumped over a pool of the pool's lending
// type, over storage the test holds, and its world writes each datagram where
// the pump tells it. Each event is handed on with the index of the slot its
// frame was read into, which the frame's delivery holds for the call: under the
// drive the machine processes the event within it, and off the drive a turn's
// record, a count, views nothing of the slot, so its post copies it and the
// slot is the pool's again when the pump returns.
//
// This target builds the machine with `SCE_TRACE_PORT=1`, so it tells the hook
// below every step it takes. Each run is held, byte for byte, to the run
// recorded beside the document, `link_events_talker.<run>.c11.json`
// (run_trace_recording.h), and `sce-build`'s
// `a_machine_talks_to_itself_the_same_in_every_lane` holds it and the Rust
// lane's recorded run of the same conversation to be one run. Recording again,
// after a change that moves a run on purpose:
//   UPDATE_EXPECT=1 ctest -R c11_integration_a_machine_talks_to_itself_over_a_loopback_link
//
// Fixtures: tests/forge/conformance/link_events/link_events_talker.scxml,
// generated at build time by `sce_generate_static_integration_c_test(...)` in
// `backends/c/tests/CMakeLists.txt`, beside the link it imports, the codecs
// that reads and its receive pool, generated as one set, with an inbox of
// sixteen inputs.

#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "../require_started.h"
#include "link_events_talked_over.h"
#include "link_events_talker_saved.h"
#include "link_events_talker_sm.h"
#include "run_trace_recording.h"

#if !LINK_EVENTS_TALKER_TRACE_PORT
#error "this target is built with SCE_TRACE_PORT=1 (backends/c/tests/CMakeLists.txt)"
#endif

#ifndef SCE_LINK_EVENTS_DIR
#error "this target is built with SCE_LINK_EVENTS_DIR, the directory of the recorded runs"
#endif

static int failures = 0;

#define CHECK(cond, what)                                                                                              \
    do {                                                                                                               \
        if (!(cond)) {                                                                                                 \
            ++failures;                                                                                                \
            fprintf(stderr, "FAIL %s:%d %s\n", __FILE__, __LINE__, what);                                              \
        }                                                                                                              \
    } while (0)

/* The facts of an instance as its host opens it: a datagram link. */
static const sce_link_opened_t DATAGRAM = {64u, 60u, false, false};

/* The seam of sce/contract.h, which the deployment defines: the reports of each
   kind, counted. */
static unsigned reports[4];

void _sce_contract_violation(sce_contract_report_t report, size_t index) {
    (void)index;
    ++reports[report];
}

/* A step as this program reads it off the trace port: its kind, the event it
   took, and the first transition its microstep took, by its source and its
   position among the source's own. A state's name is the machine's and lives
   as long as the program; an event's is copied, since the step lends it. */
#define STEPS_KEPT 32
#define EVENT_NAME_BYTES 32

typedef struct {
    sce_trace_kind_t kind;
    char event[EVENT_NAME_BYTES];
    size_t fired_count;
    const char *source;
    uint32_t index;
} taken_t;

static taken_t taken[STEPS_KEPT];
static size_t taken_count;

void link_events_talker_trace_step(const link_events_talker_t *sm, const sce_trace_step_t *step) {
    run_trace_told_of(step, link_events_talker_trace_datamodel, sm);
    if (taken_count < STEPS_KEPT) {
        taken_t *kept = &taken[taken_count];
        memset(kept, 0, sizeof(*kept));
        kept->kind = step->kind;
        if (step->event != NULL) {
            (void)snprintf(kept->event, sizeof(kept->event), "%s", step->event);
        }
        kept->fired_count = step->fired_count;
        if (step->fired_count > 0u) {
            kept->source = step->fired[0].source;
            kept->index = step->fired[0].index;
        }
    }
    ++taken_count;
}

/* An external step on `event` that took the one transition `index` of
   `source`. */
static bool took(size_t at, const char *event, const char *source, uint32_t index) {
    const taken_t *step = &taken[at];
    return at < taken_count && at < STEPS_KEPT && step->kind == SCE_TRACE_EXTERNAL && strcmp(step->event, event) == 0 &&
           step->fired_count == 1u && step->source != NULL && strcmp(step->source, source) == 0 && step->index == index;
}

/* The steps of the conversation from `begin`, the step `from`, to the
   machine's end, which are the same however the turns reach the machine: the
   turn sent; three turns each answered, and the frame of each; the turn with
   none left, which quiets the machine, and its frame; the stop; and the exit
   of the interpreter, the last step told. */
static bool took_the_conversation(size_t from) {
    size_t at = from;
    bool held = took(at++, "begin", "talking", 0u);
    for (unsigned turn = 0u; turn < 3u; ++turn) {
        held = took(at++, "talked.turn", "talking", 1u) && held;
        held = took(at++, "talked.frame", "joined", 1u) && held;
    }
    held = took(at++, "talked.turn", "talking", 2u) && held;
    held = took(at++, "talked.frame", "joined", 1u) && held;
    held = took(at++, "stop", "joined", 4u) && held;
    return held && taken_count == at + 1u && at < STEPS_KEPT && taken[at].kind == SCE_TRACE_STOP &&
           taken[at].fired_count == 0u;
}

/* A wire one way: the frames waiting to be read at its far end, and every
   frame it carried, in order. */
#define WIRE_FRAMES 8
#define WIRE_BYTES 8

typedef struct {
    uint8_t bytes[WIRE_BYTES];
    size_t len;
} frame_t;

typedef struct {
    frame_t waiting[WIRE_FRAMES];
    size_t head;
    size_t tail;
    frame_t carried[WIRE_FRAMES];
    size_t carried_count;
} wire_t;

/* What a host holds of an instance of `talked`: the wire it reads from and
   the wire it sends onto, which are one wire where the instance's own wire
   loops back, the link, and whether the host is inside a pump of it. */
typedef struct {
    wire_t *hears;
    wire_t *speaks;
    link_events_talked_link_t link;
    bool pumping;
} instance_t;

/* It hands out no piece of its own: the link is pumped over its receive pool,
   which asks for each datagram by `end_fill`. */
static bool end_rx(void *self, sce_forge_link_rx_frame_t *out) {
    (void)self;
    (void)out;
    return false;
}

/* The next datagram waiting on the wire the instance reads from, written whole
   where the pump tells it, and answered by its own length. */
static bool end_fill(void *self, uint8_t *room, size_t room_len, size_t *len) {
    wire_t *wire = ((instance_t *)self)->hears;
    const frame_t *datagram;
    size_t kept;
    if (wire->head == wire->tail) {
        return false;
    }
    datagram = &wire->waiting[wire->head % WIRE_FRAMES];
    ++wire->head;
    kept = datagram->len < room_len ? datagram->len : room_len;
    memcpy(room, datagram->bytes, kept);
    *len = datagram->len;
    return true;
}

/* Sends the frame onto the wire the instance speaks on. */
static sce_forge_link_status_t end_tx(void *self, sce_forge_link_tx_frame_t frame) {
    wire_t *wire = ((instance_t *)self)->speaks;
    frame_t sent;
    if (frame.len > WIRE_BYTES || wire->carried_count >= WIRE_FRAMES) {
        return SCE_FORGE_LINK_ERR_DRIVER;
    }
    memset(&sent, 0, sizeof(sent));
    memcpy(sent.bytes, frame.data, frame.len);
    sent.len = frame.len;
    wire->carried[wire->carried_count] = sent;
    ++wire->carried_count;
    wire->waiting[wire->tail % WIRE_FRAMES] = sent;
    ++wire->tail;
    return SCE_FORGE_LINK_OK;
}

static void end_poll(void *self, uint32_t deadline_us) {
    (void)self;
    (void)deadline_us;
}

static const sce_forge_link_ops_t END_OPS = {end_rx, end_tx, end_poll};

/* The frames of the conversation, in the order they are sent: a turn with
   three left, and each answer with one fewer, each the framer's message id 7
   and length of one byte and, behind them, the count. */
#define TURNS 4
#define TURN_BYTES 4
static const uint8_t TURN[TURNS][TURN_BYTES] = {{7u, 1u, 0u, 3u}, {7u, 1u, 0u, 2u}, {7u, 1u, 0u, 1u}, {7u, 1u, 0u, 0u}};

/* Whether `wire` carried the first `count` frames of the conversation, and
   nothing else. */
static bool carried_the_turns(const wire_t *wire, size_t count) {
    if (wire->carried_count != count || count > TURNS) {
        return false;
    }
    for (size_t at = 0u; at < count; ++at) {
        if (wire->carried[at].len != TURN_BYTES || memcmp(wire->carried[at].bytes, TURN[at], TURN_BYTES) != 0) {
            return false;
        }
    }
    return true;
}

/* The machine, in static storage, since it holds its inbox, the two wires, the
   instances its host holds, each at its slot of the machine's table, and the
   pool the instances receive into, two slots of 64 bytes over storage the test
   holds. */
#define SLOTS 2u
#define SLOT_LEN 64u

static link_events_talker_t talker;
static wire_t wires[2];
static instance_t instances[2];
static _Alignas(32) uint8_t arena[SLOTS * SLOT_LEN];
static link_events_rx_pool_over_t pool;

/* The sender of `talked`: the instance a handle names is the one the host
   holds at the handle's slot, and a send over an instance the host is inside a
   pump of is answered as backpressure. */
static link_events_talked_send_result_t send_talked(void *user_data, sce_slot_index_t instance,
                                                    const link_events_talked_sent_t *sent) {
    instance_t *held = (instance_t *)user_data;
    link_events_talked_send_result_t result;
    result.codec_status = SCE_FORGE_CODEC_OK;
    if (instance.slot >= 2u || held[instance.slot].hears == NULL) {
        result.link_status = SCE_FORGE_LINK_ERR_DRIVER;
        return result;
    }
    if (held[instance.slot].pumping) {
        result.link_status = SCE_FORGE_LINK_ERR_BACKPRESSURE;
        return result;
    }
    return link_events_talked_link_send(&held[instance.slot].link, sent);
}

/* The instance at `slot` reads from `hears` and sends onto `speaks`. */
static void stand(size_t slot, wire_t *hears, wire_t *speaks) {
    sce_forge_link_t driver;
    instances[slot].hears = hears;
    instances[slot].speaks = speaks;
    driver.ops = &END_OPS;
    driver.self = &instances[slot];
    link_events_talked_link_init(&instances[slot].link, driver);
}

/* The machine `link_events_talker`, started, its trace begun, with the sender
   of `talked` registered, over wires nothing was sent on and no instance
   stood on them, and the receive pool emptied. */
static link_events_talker_t *started(void) {
    memset(reports, 0, sizeof(reports));
    memset(wires, 0, sizeof(wires));
    memset(instances, 0, sizeof(instances));
    CHECK(link_events_rx_pool_init_over(&pool, arena, sizeof(arena), SLOTS, SLOT_LEN), "two slots of 64 bytes");
    memset(taken, 0, sizeof(taken));
    taken_count = 0u;
    run_trace_begin();
    REQUIRE_STARTED(link_events_talker_init(&talker), LINK_EVENTS_TALKER_START_OK);
    link_events_talker_run(&talker);
    link_events_talker_register_link_sender_talked(&talker, send_talked, instances);
    return &talker;
}

/* Raise `event`, which carries no data, and run what it does. */
static void raise_event(link_events_talker_t *sm, link_events_talker_event_t event) {
    link_events_talker_event_with_meta_t evt;
    memset(&evt, 0, sizeof(evt));
    evt.event = event;
    link_events_talker_raise_external(sm, &evt);
    link_events_talker_run(sm);
}

/* The host opens an instance of `talked`, and the machine takes its event. */
static sce_slot_index_t open_talked(link_events_talker_t *sm) {
    sce_slot_index_t handle = sce_slot_index_none();
    CHECK(link_events_talker_open_link_talked(sm, &DATAGRAM, &handle) == SCE_LINK_OPENED,
          "the table of talked holds two instances");
    link_events_talker_run(sm);
    return handle;
}

/* What the machine counted: the instances opened, the turns it sent and
   heard, the turns left by the last it heard, the frames, and the sends that
   failed. */
typedef struct {
    uint8_t ends;
    uint32_t said;
    uint32_t heard;
    uint8_t left;
    uint32_t frames;
    uint32_t failed;
} counted_t;

static bool counted_is(const link_events_talker_t *sm, counted_t want) {
    return link_events_talker_get_ends(sm) == want.ends && link_events_talker_get_said(sm) == want.said &&
           link_events_talker_get_heard(sm) == want.heard && link_events_talker_get_left(sm) == want.left &&
           link_events_talker_get_frames(sm) == want.frames && link_events_talker_get_failed(sm) == want.failed;
}

/* What the rows of `talked` were handed to: the machine and the handle of
   the instance, how many events were handed on in a slot the pool holds lent,
   and what the machine had counted as said when each event handed on under
   the drive returned. */
#define EVENTS_KEPT 8

typedef struct {
    link_events_talker_t *sm;
    sce_slot_index_t instance;
    unsigned taken;
    unsigned untaken;
    unsigned refused;
    unsigned in_their_slots;
    uint32_t said_in_the_call[EVENTS_KEPT];
    size_t seen;
} heard_t;

/* Whether `frame` names a slot the pool holds lent, as the delivery of the
   frame it names does. */
static void count_the_slot(heard_t *heard, sce_slot_index_t frame) {
    if (link_events_rx_pool_over_lent(&pool, frame).ptr != NULL) {
        ++heard->in_their_slots;
    }
}

/* Off the drive: the event is posted with its record, a copy, since a turn's
   record views nothing of the slot. */
static void post_talked(void *ctx, sce_slot_index_t frame, const link_events_talked_received_t *received,
                        const link_events_frame_t *header) {
    heard_t *heard = (heard_t *)ctx;
    count_the_slot(heard, frame);
    if (link_events_talker_post_talked(heard->sm, heard->instance, received, header) == SCE_LINK_POST_TAKEN) {
        ++heard->taken;
    } else {
        ++heard->untaken;
    }
}

/* Under the drive: the event is processed within the call, in the slot the
   frame's delivery holds. */
static void receive_talked(void *ctx, sce_slot_index_t frame, const link_events_talked_received_t *received,
                           const link_events_frame_t *header) {
    heard_t *heard = (heard_t *)ctx;
    count_the_slot(heard, frame);
    if (link_events_talker_receive_talked(heard->sm, heard->instance, received, header)) {
        ++heard->taken;
    } else {
        ++heard->untaken;
    }
    if (heard->seen < EVENTS_KEPT) {
        heard->said_in_the_call[heard->seen] = link_events_talker_get_said(heard->sm);
    }
    ++heard->seen;
}

static void refused_talked(void *ctx, const link_events_talked_refusal_t *refusal) {
    (void)refusal;
    ++((heard_t *)ctx)->refused;
}

/* The host pumps the instance of `talked` at `slot` over the receive pool,
   each event of its rows to `inject` with the index of its frame's slot; how
   many events the link raised. */
static size_t pump_talked(size_t slot, link_events_talked_inject_over_fn inject, heard_t *heard) {
    size_t raised;
    instances[slot].pumping = true;
    raised =
        link_events_talked_link_pump_over(&instances[slot].link, &pool, end_fill, 0u, inject, refused_talked, heard);
    instances[slot].pumping = false;
    return raised;
}

/* Every slot of the receive pool is the pool's, and none was released twice. */
static bool the_pool_is_whole(void) {
    return link_events_rx_pool_over_free_count(&pool) == SLOTS &&
           link_events_rx_pool_over_ownership_violations(&pool) == 0u;
}

/* Off the drive, over one instance whose wire loops back, each frame the
   machine sends is read by the next pump, whose events are posted and taken at
   the next step, where the answer is sent. The conversation is four turns and
   ends by itself. */
static void a_machine_talks_to_itself_over_a_wire_that_loops_back_off_the_drive(void) {
    static const counted_t FOUR_TURNS = {1u, 4u, 4u, 0u, 4u, 0u};
    heard_t heard;
    unsigned rounds = 0u;
    link_events_talker_t *sm = started();
    stand(0u, &wires[0], &wires[0]);
    memset(&heard, 0, sizeof(heard));
    heard.sm = sm;
    heard.instance = open_talked(sm);
    raise_event(sm, LINK_EVENTS_TALKER_EVENT_BEGIN);
    CHECK(carried_the_turns(&wires[0], 1u), "the turn `begin` sends");

    for (;;) {
        const size_t raised = pump_talked(0u, post_talked, &heard);
        if (raised == 0u) {
            break;
        }
        CHECK(raised == 2u, "a turn and the frame it came in");
        CHECK(the_pool_is_whole(), "a turn's record views nothing of the slot, so its post holds none");
        ++rounds;
        link_events_talker_step(sm);
    }
    CHECK(rounds == 4u, "the machine is quiet after the turn with none left");
    CHECK(heard.taken == 8u && heard.untaken == 0u && heard.refused == 0u, "the inbox took each event");
    CHECK(heard.in_their_slots == 8u, "each event was handed on with the slot its frame's delivery holds");
    CHECK(carried_the_turns(&wires[0], TURNS), "the four turns, each one fewer left");
    CHECK(counted_is(sm, FOUR_TURNS), "four turns said and heard, and the frame of each");
    raise_event(sm, LINK_EVENTS_TALKER_EVENT_STOP);
    link_events_talker_destroy(sm);

    CHECK(taken_count > 2u && taken[0].kind == SCE_TRACE_START && took(1u, "talked.opened", "waiting", 0u),
          "the run starts and takes the instance opened");
    CHECK(took_the_conversation(2u), "the steps of the conversation, and no other");
    CHECK(reports[0] + reports[1] + reports[2] + reports[3] == 0u, "no contract was reported violated");
    failures += run_trace_holds_to_the_recorded_run_in(SCE_LINK_EVENTS_DIR, "link_events_talker.posted");
}

/* Under the drive, over a pair of instances whose wires cross, the pump of the
   instance the machine hears on hands each event on to be processed within its
   call; the answer goes out over the instance the machine speaks over, and the
   pump reads it before it returns. The whole conversation runs within the one
   call, and its steps are those of the conversation off the drive. */
static void a_machine_talks_to_itself_over_crossed_wires_under_the_drive(void) {
    static const counted_t FOUR_TURNS = {2u, 4u, 4u, 0u, 4u, 0u};
    static const uint32_t SAID[EVENTS_KEPT] = {2u, 2u, 3u, 3u, 4u, 4u, 4u, 4u};
    heard_t heard;
    sce_slot_index_t mouth;
    link_events_talker_t *sm = started();
    wire_t *out = &wires[0];
    wire_t *back = &wires[1];
    stand(0u, back, out);
    stand(1u, out, back);
    memset(&heard, 0, sizeof(heard));
    heard.sm = sm;
    mouth = open_talked(sm);
    heard.instance = open_talked(sm);
    CHECK(mouth.slot == 0u && heard.instance.slot == 1u, "the instances are at the slots their host stood them at");
    raise_event(sm, LINK_EVENTS_TALKER_EVENT_BEGIN);
    CHECK(carried_the_turns(out, 1u), "the turn `begin` sends");

    CHECK(pump_talked(1u, receive_talked, &heard) == 8u, "the four turns and the frame of each, within the one call");
    CHECK(heard.taken == 8u && heard.untaken == 0u && heard.refused == 0u, "the machine processed each event");
    CHECK(heard.in_their_slots == 8u, "each event was processed in the slot its frame's delivery holds");
    CHECK(the_pool_is_whole(), "every slot is the pool's again when the pump returns, each released once");
    CHECK(heard.seen == EVENTS_KEPT && memcmp(heard.said_in_the_call, SAID, sizeof(SAID)) == 0,
          "each answer was sent before the pump handed on the next event");
    CHECK(carried_the_turns(out, TURNS), "the four turns, each one fewer left");
    CHECK(back->carried_count == 0u, "nothing goes out over the instance the machine hears on");
    CHECK(counted_is(sm, FOUR_TURNS), "four turns said and heard, and the frame of each");
    raise_event(sm, LINK_EVENTS_TALKER_EVENT_STOP);
    link_events_talker_destroy(sm);

    CHECK(taken_count > 3u && taken[0].kind == SCE_TRACE_START && took(1u, "talked.opened", "waiting", 0u) &&
              took(2u, "talked.opened", "joined", 0u),
          "the run starts and takes each instance opened");
    CHECK(took_the_conversation(3u), "the steps of the conversation, and no other");
    CHECK(reports[0] + reports[1] + reports[2] + reports[3] == 0u, "no contract was reported violated");
    failures += run_trace_holds_to_the_recorded_run_in(SCE_LINK_EVENTS_DIR, "link_events_talker.driven");
}

int main(void) {
    a_machine_talks_to_itself_over_a_wire_that_loops_back_off_the_drive();
    a_machine_talks_to_itself_over_crossed_wires_under_the_drive();
    if (failures != 0) {
        fprintf(stderr, "%d check(s) failed\n", failures);
        return 1;
    }
    printf("a machine talks to itself over a loopback link: every check passed\n");
    return 0;
}
