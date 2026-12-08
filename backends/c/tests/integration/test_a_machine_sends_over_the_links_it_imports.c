// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A C11 machine sends over the links it imports (docs/adr/0111, D3, as amended
// 2026-12-08), as the Rust machine does
// (`backends/rust/forge-conformance/tests/forge_link_sends.rs`).
//
// `link_events_speaker` imports the link `link_events_spoken` as `spoken` and
// `link_events_spoken_pooled` as `pooled`, and hands an instance of each one
// value of a row with `<send type="sce:link">`. The host here opens the
// instances, each a generated link over a wire of its own, and registers a
// sender of each link (`<machine>_register_link_sender_<link>`): the sender is
// handed the handle of the instance and the value with the event it is sent
// for, and hands them to the link's own send (`<link>_link_send`), which
// encodes the value by the row's codec and gives the frame to the driver. What
// the sender answers is the statement's outcome: a send that fails ends its
// block, so the count after it is not made, and raises `error.communication`;
// one no host serves a sender for, and one whose value fails as it is
// evaluated, raises `error.execution`.
//
// The sender runs inside the step the statement runs in. A host that pumps an
// instance under the drive is inside the pump's call when the event the pump
// handed on raises a send over that same instance: the host here answers it as
// backpressure, and posts the event instead where the answer is to go back
// over the instance it came in on.
//
// Fixtures: tests/forge/conformance/link_events/link_events_speaker.scxml,
// generated at build time by `sce_generate_static_integration_c_test(...)` in
// `backends/c/tests/CMakeLists.txt`, beside the links it imports, the codecs
// those read and the transmit pool one of them encodes into, generated as one
// set, with an inbox of sixteen inputs.

#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "../require_started.h"
#include "link_events_speaker_sm.h"

static int failures = 0;

#define CHECK(cond, what)                                                                                              \
    do {                                                                                                               \
        if (!(cond)) {                                                                                                 \
            ++failures;                                                                                                \
            fprintf(stderr, "FAIL %s:%d %s\n", __FILE__, __LINE__, what);                                              \
        }                                                                                                              \
    } while (0)

/* The facts of an instance of either link as its host opens it: a datagram
   link. */
static const sce_link_opened_t DATAGRAM = {64u, 60u, false, false};

/* The seam of sce/contract.h, which the deployment defines: the reports of each
   kind, counted. */
static unsigned reports[4];

void _sce_contract_violation(sce_contract_report_t report, size_t index) {
    (void)index;
    ++reports[report];
}

/* The wire an instance stands on: the frames waiting to be read, every frame
   sent, and whether a peer listens: with none (`unheard`) a frame is dropped,
   as the links' backpressure policy says. */
#define WIRE_FRAMES 4
#define WIRE_BYTES 8

typedef struct {
    uint8_t bytes[WIRE_BYTES];
    size_t len;
} frame_t;

typedef struct {
    frame_t pending[WIRE_FRAMES];
    size_t head;
    size_t tail;
    frame_t sent[WIRE_FRAMES];
    size_t sent_count;
    frame_t current;
    bool unheard;
} wire_t;

/* A frame for the instance's next pump to read. */
static void arrives(wire_t *wire, const uint8_t *bytes, size_t len) {
    frame_t *frame = &wire->pending[wire->tail % WIRE_FRAMES];
    memcpy(frame->bytes, bytes, len);
    frame->len = len;
    ++wire->tail;
}

static bool wire_rx(void *self, sce_forge_link_rx_frame_t *out) {
    wire_t *wire = (wire_t *)self;
    if (wire->head == wire->tail) {
        return false;
    }
    wire->current = wire->pending[wire->head % WIRE_FRAMES];
    ++wire->head;
    out->data = wire->current.bytes;
    out->len = wire->current.len;
    return true;
}

/* Sends the frame onto the wire, or, with no peer, drops it. */
static sce_forge_link_status_t wire_tx(void *self, sce_forge_link_tx_frame_t frame) {
    wire_t *wire = (wire_t *)self;
    frame_t *sent;
    if (wire->unheard) {
        return SCE_FORGE_LINK_ERR_BACKPRESSURE;
    }
    sent = &wire->sent[wire->sent_count % WIRE_FRAMES];
    memcpy(sent->bytes, frame.data, frame.len);
    sent->len = frame.len;
    ++wire->sent_count;
    return SCE_FORGE_LINK_OK;
}

static void wire_poll(void *self, uint32_t deadline_us) {
    (void)self;
    (void)deadline_us;
}

static const sce_forge_link_ops_t WIRE_OPS = {wire_rx, wire_tx, wire_poll};

static sce_forge_link_t driver_on(wire_t *wire) {
    sce_forge_link_t driver;
    driver.ops = &WIRE_OPS;
    driver.self = wire;
    return driver;
}

static bool sent_is(const wire_t *wire, size_t index, const uint8_t *bytes, size_t len) {
    return index < wire->sent_count && wire->sent[index].len == len && memcmp(wire->sent[index].bytes, bytes, len) == 0;
}

/* The frames the machine's sends are: the query `ask` sends, of id 7 and the
   window the machine starts with, the query `tell` sends, of id 8 and one
   more than that window, each its codec's two bytes, and a frame of message id
   9 and a length of none, the framer's three. */
static const uint8_t ASKED[] = {7u, 4u};
static const uint8_t TOLD[] = {8u, 5u};
static const uint8_t ECHO[] = {9u, 0u, 0u};
static const uint8_t OTHER[] = {5u, 0u, 0u};

/* What a host holds of an instance of `spoken`: the link, the wire below it,
   and whether the host is inside a pump of it. */
typedef struct {
    wire_t wire;
    link_events_spoken_link_t link;
    bool pumping;
} spoken_instance_t;

/* What a host holds of the instance of `pooled`, which encodes into the pool
   over the pool header's own storage. */
typedef struct {
    wire_t wire;
    link_events_spoken_pooled_link_t link;
} pooled_instance_t;

/* The machine, in static storage, since it holds its inbox, and the instances
   its host holds, the one of `spoken` at each slot of the machine's table. */
static link_events_speaker_t speaker;
static spoken_instance_t spoken[2];
static pooled_instance_t pooled;

/* The sender of `spoken`: the instance a handle names is the one the host
   holds at the handle's slot, and a send over an instance the host is inside a
   pump of is answered as backpressure. */
static link_events_spoken_send_result_t send_spoken(void *user_data, sce_slot_index_t instance,
                                                    const link_events_spoken_sent_t *sent) {
    spoken_instance_t *instances = (spoken_instance_t *)user_data;
    link_events_spoken_send_result_t result;
    result.codec_status = SCE_FORGE_CODEC_OK;
    if (instance.slot >= 2u) {
        result.link_status = SCE_FORGE_LINK_ERR_DRIVER;
        return result;
    }
    if (instances[instance.slot].pumping) {
        result.link_status = SCE_FORGE_LINK_ERR_BACKPRESSURE;
        return result;
    }
    return link_events_spoken_link_send(&instances[instance.slot].link, sent);
}

/* The sender of `pooled`, whose one instance the host holds. */
static link_events_spoken_pooled_send_result_t send_pooled(void *user_data, sce_slot_index_t instance,
                                                           const link_events_spoken_pooled_sent_t *sent) {
    (void)instance;
    return link_events_spoken_pooled_link_send(&((pooled_instance_t *)user_data)->link, sent);
}

/* A sender that sends nothing and counts each send it was handed. */
static link_events_spoken_send_result_t count_spoken(void *user_data, sce_slot_index_t instance,
                                                     const link_events_spoken_sent_t *sent) {
    link_events_spoken_send_result_t result;
    (void)instance;
    (void)sent;
    ++*(unsigned *)user_data;
    result.codec_status = SCE_FORGE_CODEC_OK;
    result.link_status = SCE_FORGE_LINK_OK;
    return result;
}

static void serve_spoken(link_events_speaker_t *sm) {
    link_events_speaker_register_link_sender_spoken(sm, send_spoken, spoken);
}

static void serve_pooled(link_events_speaker_t *sm) {
    link_events_speaker_register_link_sender_pooled(sm, send_pooled, &pooled);
}

/* The machine `link_events_speaker`, started, with no sender registered, and
   the instances its host holds, each over a wire nothing was sent on. */
static link_events_speaker_t *started(void) {
    memset(reports, 0, sizeof(reports));
    memset(spoken, 0, sizeof(spoken));
    memset(&pooled, 0, sizeof(pooled));
    link_events_spoken_link_init(&spoken[0].link, driver_on(&spoken[0].wire));
    link_events_spoken_link_init(&spoken[1].link, driver_on(&spoken[1].wire));
    link_events_spoken_pooled_link_init(&pooled.link, driver_on(&pooled.wire));
    REQUIRE_STARTED(link_events_speaker_init(&speaker), LINK_EVENTS_SPEAKER_START_OK);
    link_events_speaker_run(&speaker);
    return &speaker;
}

/* Raise `event`, which carries no data, and run what it does. */
static void raise_event(link_events_speaker_t *sm, link_events_speaker_event_t event) {
    link_events_speaker_event_with_meta_t evt;
    memset(&evt, 0, sizeof(evt));
    evt.event = event;
    link_events_speaker_raise_external(sm, &evt);
    link_events_speaker_run(sm);
}

/* The host opens an instance of `spoken`, and the machine takes its handle. */
static sce_slot_index_t open_spoken(link_events_speaker_t *sm) {
    sce_slot_index_t handle = sce_slot_index_none();
    CHECK(link_events_speaker_open_link_spoken(sm, &DATAGRAM, &handle) == SCE_LINK_OPENED,
          "the table of spoken holds two instances");
    link_events_speaker_run(sm);
    return handle;
}

/* The host opens the instance of `pooled`, and the machine takes its handle. */
static sce_slot_index_t open_pooled(link_events_speaker_t *sm) {
    sce_slot_index_t handle = sce_slot_index_none();
    CHECK(link_events_speaker_open_link_pooled(sm, &DATAGRAM, &handle) == SCE_LINK_OPENED,
          "the table of pooled holds one instance");
    link_events_speaker_run(sm);
    return handle;
}

/* What the machine counted: the sends that were made over `peer`, over `lane`
   and back over the instance a frame came in on, the frames it only heard, and
   the sends that raised `error.communication` and `error.execution`. */
typedef struct {
    uint32_t asked;
    uint32_t told;
    uint32_t echoed;
    uint32_t heard;
    uint32_t failed;
    uint32_t unserved;
} counted_t;

static bool counted_is(const link_events_speaker_t *sm, counted_t want) {
    return link_events_speaker_get_asked(sm) == want.asked && link_events_speaker_get_told(sm) == want.told &&
           link_events_speaker_get_echoed(sm) == want.echoed && link_events_speaker_get_heard(sm) == want.heard &&
           link_events_speaker_get_failed(sm) == want.failed && link_events_speaker_get_unserved(sm) == want.unserved;
}

/* A send hands the instance its handle names one value of the row, each field
   what its `<param>` gives: the literal 7 and the variable `window`, which
   starts as 4. The statement after it runs. */
static void a_send_hands_the_instance_one_value_of_the_row_its_event_names(void) {
    static const counted_t ONE_ASKED = {1u, 0u, 0u, 0u, 0u, 0u};
    link_events_speaker_t *sm = started();
    serve_spoken(sm);
    (void)open_spoken(sm);

    raise_event(sm, LINK_EVENTS_SPEAKER_EVENT_ASK);

    CHECK(spoken[0].wire.sent_count == 1u && sent_is(&spoken[0].wire, 0u, ASKED, sizeof(ASKED)),
          "the query's two bytes, by the codec the row names");
    CHECK(spoken[1].wire.sent_count == 0u, "no other instance was handed it");
    CHECK(counted_is(sm, ONE_ASKED), "the send was made and the statement after it ran");
    link_events_speaker_destroy(sm);
}

/* A send over a link that names a transmit pool is encoded into a slot of the
   pool, which is free again when the statement ends, its window the variable's
   4 and one more; with no slot to lend, the send fails as
   `error.communication` and ends its block, so `told` is not counted. */
static void a_send_through_a_pool_with_no_slot_to_lend_fails_and_ends_its_block(void) {
    static const counted_t ONE_TOLD_ONE_FAILED = {0u, 1u, 0u, 0u, 1u, 0u};
    static const counted_t TWO_TOLD_ONE_FAILED = {0u, 2u, 0u, 0u, 1u, 0u};
    sce_slot_handle_t taken[2];
    link_events_speaker_t *sm = started();
    serve_pooled(sm);
    (void)open_pooled(sm);

    raise_event(sm, LINK_EVENTS_SPEAKER_EVENT_TELL);
    CHECK(pooled.wire.sent_count == 1u && sent_is(&pooled.wire, 0u, TOLD, sizeof(TOLD)), "the query, through the pool");
    CHECK(link_events_tx_pool_free_count() == LINK_EVENTS_TX_POOL_SLOT_COUNT,
          "the slot is returned once the driver has copied its bytes");

    /* The host takes every slot of the pool for itself. */
    taken[0] = link_events_tx_pool_pool_acquire_for_encode();
    taken[1] = link_events_tx_pool_pool_acquire_for_encode();
    CHECK(taken[0].state != SCE_SLOT_INVALID && taken[1].state != SCE_SLOT_INVALID, "the pool lends its two slots");
    raise_event(sm, LINK_EVENTS_SPEAKER_EVENT_TELL);
    CHECK(pooled.wire.sent_count == 1u, "nothing more was sent");
    CHECK(counted_is(sm, ONE_TOLD_ONE_FAILED), "the failed send raised error.communication and its block ended");

    CHECK(link_events_tx_pool_pool_return(&taken[0]) && link_events_tx_pool_pool_return(&taken[1]),
          "the host returns the slots");
    raise_event(sm, LINK_EVENTS_SPEAKER_EVENT_TELL);
    CHECK(pooled.wire.sent_count == 2u && sent_is(&pooled.wire, 1u, TOLD, sizeof(TOLD)), "the next send is made");
    CHECK(counted_is(sm, TWO_TOLD_ONE_FAILED), "and counted");
    link_events_speaker_destroy(sm);
}

/* A field's value that fails as it is evaluated sends nothing: the statement
   raises `error.execution` before any sender is asked, and ends its block.
   `widen` makes the window 255, so the window `tell` gives, one more, is no
   uint8. */
static void a_send_whose_value_fails_asks_no_sender_and_raises_error_execution(void) {
    static const counted_t ONE_UNSERVED = {0u, 0u, 0u, 0u, 0u, 1u};
    link_events_speaker_t *sm = started();
    serve_pooled(sm);
    (void)open_pooled(sm);
    raise_event(sm, LINK_EVENTS_SPEAKER_EVENT_WIDEN);

    raise_event(sm, LINK_EVENTS_SPEAKER_EVENT_TELL);

    CHECK(pooled.wire.sent_count == 0u, "nothing was sent");
    CHECK(link_events_tx_pool_free_count() == LINK_EVENTS_TX_POOL_SLOT_COUNT, "and no slot of the pool was taken");
    CHECK(counted_is(sm, ONE_UNSERVED), "the value's failure is error.execution, and the block ended");
    link_events_speaker_destroy(sm);
}

/* A send over a handle the machine's table no longer holds fails as
   `error.communication` before any sender is asked. */
static void a_send_over_an_instance_the_table_no_longer_holds_asks_no_sender(void) {
    static const counted_t ONE_FAILED = {0u, 0u, 0u, 0u, 1u, 0u};
    unsigned asked = 0u;
    sce_slot_index_t handle;
    link_events_speaker_t *sm = started();
    link_events_speaker_register_link_sender_spoken(sm, count_spoken, &asked);
    handle = open_spoken(sm);
    CHECK(link_events_speaker_close_link_spoken(sm, handle, SCE_LINK_HOST_PEER), "the host closes the instance");
    link_events_speaker_run(sm);

    raise_event(sm, LINK_EVENTS_SPEAKER_EVENT_ASK);

    CHECK(asked == 0u, "the sender was not handed the stale handle");
    CHECK(counted_is(sm, ONE_FAILED), "the stale handle is error.communication, and the block ended");
    link_events_speaker_destroy(sm);
}

/* A send over a link its host registered no sender for raises
   `error.execution`, as a send to a processor no host registered does, and
   ends its block: a sender of the other link serves no send of this one. */
static void a_send_no_host_serves_a_sender_for_raises_error_execution(void) {
    static const counted_t ONE_UNSERVED = {0u, 0u, 0u, 0u, 0u, 1u};
    link_events_speaker_t *sm = started();
    serve_pooled(sm);
    (void)open_spoken(sm);

    raise_event(sm, LINK_EVENTS_SPEAKER_EVENT_ASK);

    CHECK(pooled.wire.sent_count == 0u && spoken[0].wire.sent_count == 0u, "nothing was sent");
    CHECK(counted_is(sm, ONE_UNSERVED), "the send no host serves is error.execution, and the block ended");
    link_events_speaker_destroy(sm);
}

/* A frame the instance's driver drops under the link's backpressure policy
   fails the send as `error.communication`, and the next send over the same
   instance, with a peer listening, is made. */
static void a_send_the_driver_drops_fails_and_the_next_is_made(void) {
    static const counted_t ONE_FAILED = {0u, 0u, 0u, 0u, 1u, 0u};
    static const counted_t ONE_ASKED_ONE_FAILED = {1u, 0u, 0u, 0u, 1u, 0u};
    link_events_speaker_t *sm = started();
    serve_spoken(sm);
    (void)open_spoken(sm);
    spoken[0].wire.unheard = true;

    raise_event(sm, LINK_EVENTS_SPEAKER_EVENT_ASK);
    CHECK(spoken[0].wire.sent_count == 0u, "the driver dropped the frame");
    CHECK(counted_is(sm, ONE_FAILED), "the driver's answer is the statement's outcome");

    spoken[0].wire.unheard = false;
    raise_event(sm, LINK_EVENTS_SPEAKER_EVENT_ASK);
    CHECK(spoken[0].wire.sent_count == 1u && sent_is(&spoken[0].wire, 0u, ASKED, sizeof(ASKED)), "the next is made");
    CHECK(counted_is(sm, ONE_ASKED_ONE_FAILED), "and counted");
    link_events_speaker_destroy(sm);
}

/* What the rows of `spoken` were handed to: the machine and the handle of the
   instance, and what the machine had counted as failed when the first event
   handed on under the drive returned. */
typedef struct {
    link_events_speaker_t *sm;
    sce_slot_index_t instance;
    unsigned taken;
    unsigned untaken;
    unsigned refused;
    bool first_seen;
    uint32_t failed_in_the_call;
} heard_t;

/* Off the drive: the event is posted with its record. */
static void post_spoken(void *ctx, const link_events_spoken_received_t *received, const link_events_frame_t *header) {
    heard_t *heard = (heard_t *)ctx;
    if (link_events_speaker_post_spoken(heard->sm, heard->instance, received, header) == SCE_LINK_POST_TAKEN) {
        ++heard->taken;
    } else {
        ++heard->untaken;
    }
}

/* Under the drive: the event is processed within the call. */
static void receive_spoken(void *ctx, const link_events_spoken_received_t *received,
                           const link_events_frame_t *header) {
    heard_t *heard = (heard_t *)ctx;
    if (link_events_speaker_receive_spoken(heard->sm, heard->instance, received, header)) {
        ++heard->taken;
    } else {
        ++heard->untaken;
    }
    if (!heard->first_seen) {
        heard->first_seen = true;
        heard->failed_in_the_call = link_events_speaker_get_failed(heard->sm);
    }
}

static void refused_spoken(void *ctx, const link_events_spoken_refusal_t *refusal) {
    (void)refusal;
    ++((heard_t *)ctx)->refused;
}

/* The host pumps the instance of `spoken` at `slot`, each event of its rows
   to `inject`; how many events the link raised. */
static size_t pump_spoken(size_t slot, link_events_spoken_inject_fn inject, heard_t *heard) {
    size_t raised;
    spoken[slot].pumping = true;
    raised = link_events_spoken_link_pump(&spoken[slot].link, 0u, inject, refused_spoken, heard);
    spoken[slot].pumping = false;
    return raised;
}

/* A send names its instance by the handle an event carries. A frame of message
   id 9 the second instance receives, posted with the instance's handle, is
   sent back over the second instance and no other, its fields read from the
   event; any other frame is only heard. */
static void a_frame_posted_is_answered_over_the_instance_it_came_in_on(void) {
    static const counted_t ONE_ECHOED_ONE_HEARD = {0u, 0u, 1u, 1u, 0u, 0u};
    sce_slot_index_t came_in_on;
    heard_t heard;
    link_events_speaker_t *sm = started();
    serve_spoken(sm);
    (void)open_spoken(sm);
    came_in_on = open_spoken(sm);
    CHECK(came_in_on.slot == 1u, "the second instance is at the second slot");
    arrives(&spoken[1].wire, ECHO, sizeof(ECHO));
    arrives(&spoken[1].wire, OTHER, sizeof(OTHER));

    memset(&heard, 0, sizeof(heard));
    heard.sm = sm;
    heard.instance = came_in_on;
    CHECK(pump_spoken(1u, post_spoken, &heard) == 2u, "one event of each frame");
    CHECK(heard.taken == 2u && heard.untaken == 0u && heard.refused == 0u, "the inbox took each");
    CHECK(spoken[1].wire.sent_count == 0u, "nothing is answered before the machine's step");
    link_events_speaker_step(sm);

    CHECK(spoken[1].wire.sent_count == 1u && sent_is(&spoken[1].wire, 0u, ECHO, sizeof(ECHO)),
          "the frame's message id and a length of none, by the framer");
    CHECK(spoken[0].wire.sent_count == 0u, "no other instance was handed it");
    CHECK(counted_is(sm, ONE_ECHOED_ONE_HEARD), "one frame answered and one only heard");
    link_events_speaker_destroy(sm);
}

/* docs/adr/0086, section 8, item 8: a row's event is its link's to raise, and
   the coupling hands the machine its record. A delivery under the event's name
   that carries the record as text, which a host or a peer hands the machine by
   name, carries no record of the link: the machine refuses it whole at its
   door and takes `error.execution` in its place, and neither transition of the
   frame runs. The text is the JSON of a frame of message id 5 from the instance
   the host opened, which the door lifted into the frame's record before. */
static void a_frame_handed_by_name_as_text_is_refused_at_the_door(void) {
    static const counted_t ONE_UNSERVED = {0u, 0u, 0u, 0u, 0u, 1u};
    char text[96];
    sce_slot_index_t handle;
    link_events_speaker_event_with_meta_t evt;
    link_events_speaker_t *sm = started();
    serve_spoken(sm);
    handle = open_spoken(sm);

    (void)snprintf(text, sizeof(text), "{\"link\":{\"slot\":%u,\"generation\":%llu},\"msg_id\":5,\"payload_len\":0}",
                   (unsigned)handle.slot, (unsigned long long)handle.generation);
    memset(&evt, 0, sizeof(evt));
    evt.event = LINK_EVENTS_SPEAKER_EVENT_SPOKEN_FRAME;
    evt.data = text;
    link_events_speaker_raise_external(sm, &evt);
    link_events_speaker_run(sm);

    CHECK(spoken[0].wire.sent_count == 0u, "nothing was sent");
    CHECK(counted_is(sm, ONE_UNSERVED), "error.execution was taken in the delivery's place, and no frame was heard");
    link_events_speaker_destroy(sm);
}

/* The sender is called inside the step the statement runs in. Under the drive
   that step runs inside the pump's call, so the host here does not hand the
   answer to the instance it is pumping and answers backpressure: the machine
   is told the send failed, within the call. */
static void a_send_over_the_instance_being_pumped_under_the_drive_is_answered_at_once(void) {
    static const counted_t ONE_FAILED = {0u, 0u, 0u, 0u, 1u, 0u};
    heard_t heard;
    link_events_speaker_t *sm = started();
    serve_spoken(sm);
    memset(&heard, 0, sizeof(heard));
    heard.sm = sm;
    heard.instance = open_spoken(sm);
    arrives(&spoken[0].wire, ECHO, sizeof(ECHO));

    CHECK(pump_spoken(0u, receive_spoken, &heard) == 1u, "the one event of the frame");

    CHECK(heard.taken == 1u && heard.untaken == 0u, "the machine processed the event within the call");
    CHECK(heard.first_seen && heard.failed_in_the_call == 1u,
          "the send answered, and its error was processed, within the pump's call");
    CHECK(spoken[0].wire.sent_count == 0u, "nothing was sent");
    CHECK(counted_is(sm, ONE_FAILED), "the send failed and its block ended");
    link_events_speaker_destroy(sm);
}

/* A registration replaces the one before it, and registering none again leaves
   the link unserved. */
static void a_registration_replaces_the_sender_registered_before_it(void) {
    static const counted_t ONE_ASKED = {1u, 0u, 0u, 0u, 0u, 0u};
    static const counted_t ONE_ASKED_ONE_UNSERVED = {1u, 0u, 0u, 0u, 0u, 1u};
    unsigned before = 0u;
    link_events_speaker_t *sm = started();
    link_events_speaker_register_link_sender_spoken(sm, count_spoken, &before);
    serve_spoken(sm);
    (void)open_spoken(sm);

    raise_event(sm, LINK_EVENTS_SPEAKER_EVENT_ASK);
    CHECK(before == 0u, "the second registration replaced the first");
    CHECK(spoken[0].wire.sent_count == 1u && sent_is(&spoken[0].wire, 0u, ASKED, sizeof(ASKED)),
          "the sender registered last was handed the value");
    CHECK(counted_is(sm, ONE_ASKED), "and the send was made");

    link_events_speaker_register_link_sender_spoken(sm, NULL, NULL);
    raise_event(sm, LINK_EVENTS_SPEAKER_EVENT_ASK);
    CHECK(spoken[0].wire.sent_count == 1u, "a link with no sender sends nothing");
    CHECK(counted_is(sm, ONE_ASKED_ONE_UNSERVED), "and its send is error.execution");
    link_events_speaker_destroy(sm);
}

int main(void) {
    a_send_hands_the_instance_one_value_of_the_row_its_event_names();
    a_send_through_a_pool_with_no_slot_to_lend_fails_and_ends_its_block();
    a_send_whose_value_fails_asks_no_sender_and_raises_error_execution();
    a_send_over_an_instance_the_table_no_longer_holds_asks_no_sender();
    a_send_no_host_serves_a_sender_for_raises_error_execution();
    a_send_the_driver_drops_fails_and_the_next_is_made();
    a_frame_posted_is_answered_over_the_instance_it_came_in_on();
    a_frame_handed_by_name_as_text_is_refused_at_the_door();
    a_send_over_the_instance_being_pumped_under_the_drive_is_answered_at_once();
    a_registration_replaces_the_sender_registered_before_it();
    if (failures != 0) {
        fprintf(stderr, "%d check(s) failed\n", failures);
        return 1;
    }
    printf("a machine sends over the links it imports: every check passed\n");
    return 0;
}
