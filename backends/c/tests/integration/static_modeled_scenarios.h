// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The machines of the sce-static fixtures `docs/formal` has a model of (`static_overflow`,
// `static_wrapping_counter`, `static_host_call`, docs/adr/0156, D17), bound to the scenario driver
// (`static_scenario_harness.h`): their readers, the recording host of `static_host_call` and
// `<machine>_scenario`. `test_static_scalars.c` replays their scenarios beside every other
// machine's, and `test_a_run_of_a_scenario_is_a_behaviour_of_its_model.c` replays the same
// scenarios with each machine's trace port on and holds each run to the recorded run of its model,
// so the two programs drive one binding of each machine.

#ifndef SCE_TESTS_STATIC_MODELED_SCENARIOS_H
#define SCE_TESTS_STATIC_MODELED_SCENARIOS_H

#include "static_host_call_sm.h"
#include "static_overflow_sm.h"
#include "static_scenario_harness.h"
#include "static_wrapping_counter_sm.h"

// static_overflow
VARIABLE_READER(static_overflow, level)
VARIABLE_READER(static_overflow, refusals)
static const name_value_t overflow_states[] = {
    {"waiting", STATIC_OVERFLOW_STATE_WAITING},
    {"probed", STATIC_OVERFLOW_STATE_PROBED},
};
static const variable_t overflow_variables[] = {
    {"level", static_overflow_read_level},
    {"refusals", static_overflow_read_refusals},
};
STATIC_SCENARIO(static_overflow, overflow_states, overflow_variables, NULL, no_lists, no_records)

// static_wrapping_counter
VARIABLE_READER(static_wrapping_counter, ticks)
VARIABLE_READER(static_wrapping_counter, fuel)
VARIABLE_READER(static_wrapping_counter, refusals)
static const name_value_t wrapping_counter_states[] = {
    {"counting", STATIC_WRAPPING_COUNTER_STATE_COUNTING},
    {"near", STATIC_WRAPPING_COUNTER_STATE_NEAR},
};
static const variable_t wrapping_counter_variables[] = {
    {"ticks", static_wrapping_counter_read_ticks},
    {"fuel", static_wrapping_counter_read_fuel},
    {"refusals", static_wrapping_counter_read_refusals},
};
STATIC_SCENARIO(static_wrapping_counter, wrapping_counter_states, wrapping_counter_variables, NULL, no_lists,
                no_records)

// static_host_call: a native host action takes the machine's variables as typed
// arguments, each read when the call is made. The machine publishes no variable,
// so what it holds is read from what it told its host: the host installed here
// writes each call as the compact JSON a scenario's `host_calls` states, `action`
// first and then `args`, and hands back what it heard since it was last asked.
static struct {
    char text[1024];
    size_t len;
} host_heard;

static void host_hears(const char *call) {
    const size_t size = strlen(call);
    /* A call that does not fit is left out, which the comparison then reports. */
    if (host_heard.len + size + 2u >= sizeof(host_heard.text)) {
        return;
    }
    if (host_heard.len > 0u) {
        host_heard.text[host_heard.len++] = ',';
    }
    memcpy(host_heard.text + host_heard.len, call, size + 1u);
    host_heard.len += size;
}

static void host_hears_show_attempts(void *user_data, uint32_t count, bool exhausted) {
    (void)user_data;
    char call[96];
    (void)snprintf(call, sizeof(call), "{\"action\":\"showAttempts\",\"args\":[%u,%s]}", (unsigned)count,
                   exhausted ? "true" : "false");
    host_hears(call);
}

/* An argument that may be absent is the struct `sce/c/forge/optional.h` declares for its
 * element (docs/adr/0055, step 10), which a scenario states as `null` when it is not
 * present and as its value when it is. */
static void host_hears_show_due(void *user_data, sce_optional_int32_t day, sce_optional_bool_t urgent) {
    (void)user_data;
    char day_text[16];
    if (day.present) {
        (void)snprintf(day_text, sizeof(day_text), "%d", (int)day.value);
    } else {
        (void)snprintf(day_text, sizeof(day_text), "null");
    }
    const char *urgent_text = !urgent.present ? "null" : (urgent.value ? "true" : "false");
    char call[96];
    (void)snprintf(call, sizeof(call), "{\"action\":\"showDue\",\"args\":[%s,%s]}", day_text, urgent_text);
    host_hears(call);
}

static const char *host_call_heard(void *sm) {
    static char taken[sizeof(host_heard.text) + 2u];
    (void)sm;
    (void)snprintf(taken, sizeof(taken), "[%s]", host_heard.text);
    host_heard.len = 0u;
    host_heard.text[0] = '\0';
    return taken;
}

/* The host is installed with the machine, before its first entry calls it. */
static void host_call_start(static_host_call_t *sm) {
    static_host_call_actions_t host;
    memset(&host, 0, sizeof(host));
    host.show_attempts = host_hears_show_attempts;
    host.show_due = host_hears_show_due;
    host_heard.len = 0u;
    host_heard.text[0] = '\0';
    if (static_host_call_init_with_actions(sm, &host) != STATIC_HOST_CALL_START_OK) {
        (void)fprintf(stderr, "static_host_call: FAIL - a complete vtable was refused\n");
    }
}

static const name_value_t host_call_states[] = {
    {"idle", STATIC_HOST_CALL_STATE_IDLE},
};
/* No variable is published; the empty name matches no scenario's. */
static const variable_t host_call_variables[] = {
    {"", NULL},
};
STATIC_SCENARIO_HOSTED(static_host_call, host_call_states, host_call_variables, host_call_start(&sm), host_call_heard)

#endif
