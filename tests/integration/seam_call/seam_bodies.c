// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// docs/adr/0170, the amendment for a C++ machine that calls a seam: the one C
// source of static_datamodel_generated_cpp_test that includes the C11 headers
// of the seams stock, label and meter. It holds a body of each, the world below
// it and the clock its calls are timed by, and it defines the entries of the
// three seams (STOCK_SEAM_ENTRIES, LABEL_SEAM_ENTRIES, METER_SEAM_ENTRIES),
// which the C++ machines shop, desk and gauge declare for themselves and call. The bodies and the worlds are the ones
// backends/c/tests/integration/test_a_statechart_calls_a_seam.c runs a C11
// machine over, so the two lanes are held to one run.
//
// Compiled as C11 against the C forge runtime and the C seam runtime, apart
// from the C++ that links it: the two forge runtimes name their headers alike,
// and one target reads one of them.

#include "seam_bodies.h"

#include <stdlib.h>
#include <string.h>

// The entries of each seam are defined by this source and by no other of the
// program.
#define STOCK_SEAM_ENTRIES
#define LABEL_SEAM_ENTRIES
#define METER_SEAM_ENTRIES
#include "label.h"
#include "meter.h"
#include "stock.h"

// The clock a caller times its calls by, in microseconds: it moves step each
// time it is read, so a call of an operation that returns within a time takes
// step microseconds, and a still clock is one whose step is 0.
typedef struct {
    uint64_t now;
    uint64_t step;
} stepping_clock_t;

static uint64_t read_clock(void *user_data) {
    stepping_clock_t *clock = (stepping_clock_t *)user_data;
    clock->now += clock->step;
    return clock->now;
}

// ── The seam stock ───────────────────────────────────────────────────

// The world below the seam: a shelf of on_hand items, which gives up to what
// is wanted of it and takes back what is put on it.
struct stock_world {
    uint16_t on_hand;
};

uint16_t stock_world_take(stock_world_t *world, uint16_t wanted) {
    const uint16_t taken = wanted < world->on_hand ? wanted : world->on_hand;
    world->on_hand = (uint16_t)(world->on_hand - taken);
    return taken;
}

void stock_world_put(stock_world_t *world, uint16_t count) {
    world->on_hand = (uint16_t)(world->on_hand + count);
}

// The body: it reserves what the world takes off the shelf and restocks by
// putting the items back. One that is overreaching answers one more than the
// world gave it.
struct stock {
    bool overreaching;
};

uint16_t stock_reserve(stock_t *self, stock_world_t *world, uint16_t wanted) {
    const uint16_t taken = stock_world_take(world, wanted);
    return self->overreaching ? (uint16_t)(taken + 1u) : taken;
}

void stock_restock(stock_t *self, stock_world_t *world, uint16_t count) {
    (void)self;
    stock_world_put(world, count);
}

bool stock_invariant(const stock_t *self) {
    (void)self;
    return true;
}

struct seam_stock_deployment {
    stock_t body;
    stock_world_t shelf;
    stepping_clock_t clock;
    stock_caller_t caller;
};

seam_stock_deployment_t *seam_stock_deploy(bool overreaching, uint16_t on_hand, uint64_t clock_step) {
    seam_stock_deployment_t *deployment = (seam_stock_deployment_t *)calloc(1u, sizeof(*deployment));
    if (deployment == NULL) {
        return NULL;
    }
    deployment->body.overreaching = overreaching;
    deployment->shelf.on_hand = on_hand;
    deployment->clock.step = clock_step;
    deployment->caller.body = &deployment->body;
    deployment->caller.world = &deployment->shelf;
    deployment->caller.clock = read_clock;
    deployment->caller.clock_data = &deployment->clock;
    return deployment;
}

struct stock_caller *seam_stock_caller(seam_stock_deployment_t *deployment) {
    return &deployment->caller;
}

uint16_t seam_stock_on_hand(const seam_stock_deployment_t *deployment) {
    return deployment->shelf.on_hand;
}

void seam_stock_retire(seam_stock_deployment_t *deployment) {
    free(deployment);
}

// ── The seam label ───────────────────────────────────────────────────

const uint8_t SEAM_LABEL_READ_CODE[SEAM_LABEL_READ_CODE_LEN] = {0x01, 0xff, 0x00};

// The world below the seam. It keeps the last name and code it printed and the
// last title and code it filed, and counts each.
struct label_world {
    unsigned prints;
    sce_static_string_8_t printed_name;
    sce_static_bytes_4_t printed_code;
    unsigned files;
    sce_static_string_16_t filed_title;
    sce_static_bytes_4_t filed_code;
};

sce_static_string_16_t label_world_print(label_world_t *world, const sce_static_string_8_t *name,
                                         const sce_static_bytes_4_t *code) {
    world->prints += 1u;
    world->printed_name = *name;
    world->printed_code = *code;
    // The name, a dash and the length of the code, one digit: at most the
    // eight bytes of a name and two more, which fit sixteen.
    char title[sizeof(name->data) + 2u];
    size_t at = 0;
    while (at + 1u < sizeof(name->data) && name->data[at] != '\0') {
        title[at] = name->data[at];
        ++at;
    }
    title[at++] = '-';
    title[at++] = (char)('0' + (int)(code->len % 10u));
    title[at] = '\0';
    return sce_static_string_16_of(title);
}

sce_static_bytes_4_t label_world_read(label_world_t *world, const sce_static_string_8_t *name) {
    (void)world;
    (void)name;
    const sce_forge_bytes_view_t code = {.data = SEAM_LABEL_READ_CODE, .len = SEAM_LABEL_READ_CODE_LEN};
    return sce_static_bytes_4_of(code);
}

void label_world_put(label_world_t *world, const sce_static_string_16_t *title, const sce_static_bytes_4_t *code) {
    world->files += 1u;
    world->filed_title = *title;
    world->filed_code = *code;
}

// The body: titled by the world's printer, scanned by its reader, and filed in
// its cabinet, but for what `answers` says of it.
struct label {
    seam_label_body_t answers;
};

sce_static_string_16_t label_title(label_t *self, label_world_t *world, const sce_static_string_8_t *name,
                                   const sce_static_bytes_4_t *code) {
    const sce_static_string_16_t printed = label_world_print(world, name, code);
    return self->answers == SEAM_LABEL_UNTITLED ? sce_static_string_16_of("") : printed;
}

sce_static_bytes_4_t label_scan(label_t *self, label_world_t *world, const sce_static_string_8_t *name) {
    sce_static_bytes_4_t read = label_world_read(world, name);
    if (self->answers == SEAM_LABEL_OVERLONG) {
        // A length the buffer does not hold: what a body written in C can
        // answer and a body the seam's proof admits cannot.
        read.len = sizeof(read.data) + 5u;
    }
    return read;
}

void label_file(label_t *self, label_world_t *world, const sce_static_string_16_t *title,
                const sce_static_bytes_4_t *code) {
    (void)self;
    label_world_put(world, title, code);
}

bool label_invariant(const label_t *self) {
    (void)self;
    return true;
}

struct seam_label_deployment {
    label_t body;
    label_world_t office;
    stepping_clock_t clock;
    label_caller_t caller;
};

seam_label_deployment_t *seam_label_deploy(seam_label_body_t body, uint64_t clock_step) {
    seam_label_deployment_t *deployment = (seam_label_deployment_t *)calloc(1u, sizeof(*deployment));
    if (deployment == NULL) {
        return NULL;
    }
    deployment->body.answers = body;
    deployment->clock.step = clock_step;
    deployment->caller.body = &deployment->body;
    deployment->caller.world = &deployment->office;
    deployment->caller.clock = read_clock;
    deployment->caller.clock_data = &deployment->clock;
    return deployment;
}

struct label_caller *seam_label_caller(seam_label_deployment_t *deployment) {
    return &deployment->caller;
}

unsigned seam_label_prints(const seam_label_deployment_t *deployment) {
    return deployment->office.prints;
}

const char *seam_label_printed_name(const seam_label_deployment_t *deployment) {
    return deployment->office.printed_name.data;
}

size_t seam_label_printed_code(const seam_label_deployment_t *deployment, const uint8_t **code) {
    *code = deployment->office.printed_code.data;
    return deployment->office.printed_code.len;
}

unsigned seam_label_files(const seam_label_deployment_t *deployment) {
    return deployment->office.files;
}

const char *seam_label_filed_title(const seam_label_deployment_t *deployment) {
    return deployment->office.filed_title.data;
}

size_t seam_label_filed_code(const seam_label_deployment_t *deployment, const uint8_t **code) {
    *code = deployment->office.filed_code.data;
    return deployment->office.filed_code.len;
}

void seam_label_retire(seam_label_deployment_t *deployment) {
    free(deployment);
}

// ── The seam meter ───────────────────────────────────────────────────

const uint8_t SEAM_METER_SEAL[SEAM_METER_SEAL_LEN] = {0x00, 0xff, 0x01};

// The world below the seam: a cabinet that keeps the last seal it filed, and
// counts each.
struct meter_world {
    unsigned files;
    sce_optional_bytes_4_t filed;
};

void meter_world_put(meter_world_t *world, const sce_optional_bytes_4_t *seal) {
    world->files += 1u;
    world->filed = *seal;
}

// The body: it answers tagged as `answers` says, counts the bytes of the seal
// sealed is given, and files the seal stamp is given.
struct meter {
    seam_meter_body_t answers;
};

sce_optional_bytes_4_t meter_tagged(meter_t *self, meter_world_t *world) {
    (void)world;
    sce_optional_bytes_4_t seal;
    memset(&seal, 0, sizeof(seal));
    if (self->answers == SEAM_METER_ABSENT) {
        return seal;
    }
    seal.present = true;
    if (self->answers == SEAM_METER_SEALS) {
        memcpy(seal.value.data, SEAM_METER_SEAL, SEAM_METER_SEAL_LEN);
        seal.value.len = SEAM_METER_SEAL_LEN;
    } else if (self->answers == SEAM_METER_OVERLONG) {
        // A length the buffer does not hold: what a body written in C can
        // answer and a body the seam's proof admits cannot.
        seal.value.len = sizeof(seal.value.data) + 5u;
    }
    return seal;
}

uint8_t meter_sealed(meter_t *self, meter_world_t *world, const sce_optional_bytes_4_t *seal) {
    (void)self;
    (void)world;
    return seal->present ? (uint8_t)seal->value.len : 0u;
}

void meter_stamp(meter_t *self, meter_world_t *world, const sce_optional_bytes_4_t *seal) {
    (void)self;
    meter_world_put(world, seal);
}

bool meter_invariant(const meter_t *self) {
    (void)self;
    return true;
}

struct seam_meter_deployment {
    meter_t body;
    meter_world_t cabinet;
    stepping_clock_t clock;
    meter_caller_t caller;
};

seam_meter_deployment_t *seam_meter_deploy(seam_meter_body_t body) {
    seam_meter_deployment_t *deployment = (seam_meter_deployment_t *)calloc(1u, sizeof(*deployment));
    if (deployment == NULL) {
        return NULL;
    }
    deployment->body.answers = body;
    deployment->caller.body = &deployment->body;
    deployment->caller.world = &deployment->cabinet;
    deployment->caller.clock = read_clock;
    deployment->caller.clock_data = &deployment->clock;
    return deployment;
}

struct meter_caller *seam_meter_caller(seam_meter_deployment_t *deployment) {
    return &deployment->caller;
}

unsigned seam_meter_files(const seam_meter_deployment_t *deployment) {
    return deployment->cabinet.files;
}

bool seam_meter_filed(const seam_meter_deployment_t *deployment, const uint8_t **seal, size_t *len) {
    *seal = deployment->cabinet.filed.value.data;
    *len = deployment->cabinet.filed.present ? deployment->cabinet.filed.value.len : 0u;
    return deployment->cabinet.filed.present;
}

void seam_meter_retire(seam_meter_deployment_t *deployment) {
    free(deployment);
}
