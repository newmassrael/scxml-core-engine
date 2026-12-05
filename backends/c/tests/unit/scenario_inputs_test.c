// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The C11 lane's reader of a scenario's inputs (integration/scenario_inputs.h,
// docs/adr/0115, D15), held to what `sce_build::run_trace`, the reader of
// reference, takes and refuses:
//
//   * a scenario of the version the lane's trace port writes is read, each
//     input with its data, null or a value;
//   * a scenario of another version, or one that names none, is refused, so a
//     scenario written before the form moved is not replayed as this one;
//   * an input without its `data` is refused, as one with a member the form
//     does not have is.
//
// Header-only code; nothing here allocates.

#include <stdio.h>
#include <string.h>

#include <sce/trace_port.h>

#include "../integration/scenario_inputs.h"

static int failures = 0;

#define CHECK(condition, ...)                                                                                          \
    do {                                                                                                               \
        if (!(condition)) {                                                                                            \
            (void)fprintf(stderr, "FAIL %s:%d: ", __FILE__, __LINE__);                                                 \
            (void)fprintf(stderr, __VA_ARGS__);                                                                        \
            (void)fputc('\n', stderr);                                                                                 \
            ++failures;                                                                                                \
        }                                                                                                              \
    } while (0)

// A scenario of `version` whose inputs are `inputs`, the JSON of the array,
// written into `out` of `cap` bytes.
static const char *scenario_of(char *out, size_t cap, const char *version, const char *inputs) {
    const int len = snprintf(out, cap,
                             "{\"version\": %s, \"lane\": \"model\", \"steps\": [{\"kind\": \"start\", \"entered\": "
                             "[\"locked\"], \"configuration\": [\"locked\"], \"datamodel\": null, \"called\": []}], "
                             "\"inputs\": %s}",
                             version, inputs);
    return len > 0 && (size_t)len < cap ? out : "";
}

static bool parsed(const char *text, scenario_t *out) {
    return scenario_parse(text, strlen(text), out);
}

static void a_scenario_of_this_version_is_read_with_its_data(void) {
    static scenario_t scenario;
    char text[1024];
    char version[16];
    (void)snprintf(version, sizeof(version), "%u", (unsigned)SCE_TRACE_FORMAT_VERSION);
    const char *inputs = "[{\"kind\": \"arrive\", \"after\": 1, \"event\": \"coin\", \"data\": null}, "
                         "{\"kind\": \"due\", \"after\": 2, \"event\": \"relock\", \"data\": {\"n\": 3}}]";
    CHECK(parsed(scenario_of(text, sizeof(text), version, inputs), &scenario), "a scenario of version %s is read",
          version);
    CHECK(scenario.count == 2u, "both inputs are read, not %zu", scenario.count);
    CHECK(scenario.inputs[0].kind == SCENARIO_ARRIVE && scenario.inputs[0].after == 1u &&
              strcmp(scenario.inputs[0].event, "coin") == 0 && !scenario.inputs[0].has_data,
          "the first input arrives after one step and carries no data");
    CHECK(scenario.inputs[1].kind == SCENARIO_DUE && scenario.inputs[1].after == 2u &&
              strcmp(scenario.inputs[1].event, "relock") == 0 && scenario.inputs[1].has_data &&
              strcmp(scenario.inputs[1].data, "{\"n\": 3}") == 0,
          "the second comes due after two steps with the data it carries, as written: '%s'", scenario.inputs[1].data);
}

static void a_scenario_of_another_version_or_none_is_refused(void) {
    static scenario_t scenario;
    char text[1024];
    char other[16];
    const char *inputs = "[{\"kind\": \"arrive\", \"after\": 1, \"event\": \"coin\", \"data\": null}]";
    (void)snprintf(other, sizeof(other), "%u", (unsigned)SCE_TRACE_FORMAT_VERSION - 1u);
    CHECK(!parsed(scenario_of(text, sizeof(text), other, inputs), &scenario),
          "a scenario of version %s, before the form moved, is refused", other);
    (void)snprintf(other, sizeof(other), "%u", (unsigned)SCE_TRACE_FORMAT_VERSION + 1u);
    CHECK(!parsed(scenario_of(text, sizeof(text), other, inputs), &scenario),
          "a scenario of version %s, after it, is refused", other);
    CHECK(!parsed("{\"lane\": \"model\", \"steps\": [], \"inputs\": []}", &scenario),
          "a scenario that names no version is refused");
    CHECK(!parsed("{}", &scenario), "an empty object is no scenario");
}

static void an_input_without_its_data_is_refused(void) {
    static scenario_t scenario;
    char text[1024];
    char version[16];
    (void)snprintf(version, sizeof(version), "%u", (unsigned)SCE_TRACE_FORMAT_VERSION);
    CHECK(
        !parsed(scenario_of(text, sizeof(text), version, "[{\"kind\": \"arrive\", \"after\": 1, \"event\": \"coin\"}]"),
                &scenario),
        "an input without its data is refused");
    CHECK(!parsed(scenario_of(text, sizeof(text), version,
                              "[{\"kind\": \"arrive\", \"after\": 1, \"event\": \"coin\", \"data\": null, "
                              "\"note\": \"x\"}]"),
                  &scenario),
          "an input with a member the form does not have is refused");
}

int main(void) {
    a_scenario_of_this_version_is_read_with_its_data();
    a_scenario_of_another_version_or_none_is_refused();
    an_input_without_its_data_is_refused();
    if (failures != 0) {
        (void)fprintf(stderr, "scenario inputs: %d check(s) failed\n", failures);
        return 1;
    }
    (void)printf("scenario inputs: ok\n");
    return 0;
}
