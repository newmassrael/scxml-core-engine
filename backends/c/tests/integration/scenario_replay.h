// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A scenario of a formal properties fixture, replayed by the C11 lane
// (docs/adr/0115, D15 and the converse of D8): the events the model's
// environment put on a queue, given to a generated machine with its trace port
// on, and the run the port is told held to the recorded run `<name>.c11.json`
// beside the scenario, in the scenario's own directory, byte for byte
// (run_trace_recording.h). `sce_build::formal::replay` judges each recorded run
// to be the scenario's, step for step, as it judges the Rust lane's. A driver
// says what its machine does with an input (`scenario_machine_t`), since each
// generated machine has types and functions of its own names, and hands each
// step its hook is told to `run_trace_told` or `run_trace_told_of`.
//
// The harness gives an input once the machine has taken every step it can,
// which is after the step the input names unless the model's environment put
// it on the queue in the middle of a macrostep. A macrostep that also sends to
// its own external queue after that point would take the two in another order
// here; the judge then finds the runs part, which is a defect of this harness
// to settle, and not a verdict about the document. A delayed send comes due by
// the clock moving to the next deadline, which is the earliest, and that move
// makes every send of the deadline due at once, where the model's time may make
// them due one at a time with steps between: a `due` input that finds no send
// pending was given by the move before it, and gives nothing. Two sends of one
// deadline that the model makes due around another event, or a later deadline
// made due first, is a run no clock replays, and the judge finds the runs part.

#ifndef SCE_C_TESTS_SCENARIO_REPLAY_H
#define SCE_C_TESTS_SCENARIO_REPLAY_H

#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "run_trace_recording.h"
#include "scenario_inputs.h"

#define SCENARIO_SUFFIX ".scenario.json"

// What a driver does with its machine. Each `data` is the JSON text the
// scenario gives the event (docs/adr/0156, D17), and NULL for an event that
// carries none; it stays where it is until `end`.
typedef struct {
    // The machine's name, for a message.
    const char *name;
    // Start the machine, its clock at 0 where it has one.
    void (*start)(void);
    // Put the event on the machine's external queue and let it take every step
    // it can. False when it is no event of the machine.
    bool (*arrive)(const char *event, const char *data);
    // Hand the event to the running child at the end of the path `child`, and
    // let the machine and its children take every step they can. False when no
    // child of that path runs. NULL for a machine that invokes none.
    bool (*arrive_at_child)(const char *child, const char *event, const char *data);
    // The milliseconds until the next delayed send is due, and -1 when none is
    // pending. NULL for a machine that delays none, with `advance_ms`.
    int64_t (*next_due_ms)(void);
    // Move the clock on, and let the machine take every step it can.
    void (*advance_ms)(uint64_t ms);
    // Take the machine down. False when its hook was handed another machine.
    bool (*end)(void);
} scenario_machine_t;

// The name of the scenario at `path`: its file's name without its suffix.
static inline bool scenario_name(const char *path, char *out, size_t cap) {
    const char *slash = strrchr(path, '/');
    const char *base = slash != NULL ? slash + 1 : path;
    const size_t len = strlen(base);
    const size_t suffix = strlen(SCENARIO_SUFFIX);
    if (len <= suffix || strcmp(base + len - suffix, SCENARIO_SUFFIX) != 0 || len - suffix >= cap) {
        return false;
    }
    memcpy(out, base, len - suffix);
    out[len - suffix] = '\0';
    return true;
}

// The directory of the scenario at `path`, where its recorded runs are.
static inline bool scenario_dir(const char *path, char *out, size_t cap) {
    const char *slash = strrchr(path, '/');
    if (slash == NULL) {
        if (cap < 2u) {
            return false;
        }
        out[0] = '.';
        out[1] = '\0';
        return true;
    }
    const size_t len = (size_t)(slash - path);
    if (len >= cap) {
        return false;
    }
    memcpy(out, path, len);
    out[len] = '\0';
    return true;
}

// Give the started `machine` one input of the scenario `name`. 0 when it took it.
static inline int scenario_give_one(const scenario_machine_t *machine, const char *name,
                                    const scenario_input_t *input) {
    const char *data = input->has_data ? input->data : NULL;
    if (run_trace_count < input->after) {
        (void)fprintf(stderr,
                      "scenario: FAIL - %s: the machine took %zu steps, and the model %zu before `%s` "
                      "came\n",
                      name, run_trace_count, input->after, input->event);
        return 1;
    }
    if (input->kind == SCENARIO_DUE) {
        // None pending: the send came due with an earlier one of its deadline,
        // and the run held to the recorded one says whether it did.
        const int64_t wait = machine->next_due_ms != NULL ? machine->next_due_ms() : -1;
        if (wait >= 0) {
            machine->advance_ms((uint64_t)wait);
        }
        return 0;
    }
    if (input->child[0] != '\0') {
        if (machine->arrive_at_child == NULL || !machine->arrive_at_child(input->child, input->event, data)) {
            (void)fprintf(stderr, "scenario: FAIL - %s: `%s` came to a child, and no child of `%s` is running in %s\n",
                          name, input->event, input->child, machine->name);
            return 1;
        }
        return 0;
    }
    if (!machine->arrive(input->event, data)) {
        (void)fprintf(stderr, "scenario: FAIL - %s: `%s` is no event of %s\n", name, input->event, machine->name);
        return 1;
    }
    return 0;
}

// Run `machine` from its start through each input of `scenario`, named `name`.
// 0 when it took them all.
static inline int scenario_give(const scenario_machine_t *machine, const char *name, const scenario_t *scenario) {
    run_trace_begin();
    machine->start();
    int bad = 0;
    for (size_t i = 0u; i < scenario->count && !bad; ++i) {
        bad = scenario_give_one(machine, name, &scenario->inputs[i]);
    }
    if (!machine->end()) {
        (void)fprintf(stderr, "scenario: FAIL - %s: the hook was handed another machine than the one run\n", name);
        bad = 1;
    }
    return bad;
}

// Give `machine` each input of the scenario at `path`, and hold the run to its
// recorded one. 0 when it holds, or was recorded.
static inline int scenario_is_its_run(const scenario_machine_t *machine, const char *path) {
    static scenario_t scenario;
    char name[256];
    char dir[1024];
    if (!scenario_name(path, name, sizeof(name))) {
        (void)fprintf(stderr, "scenario: FAIL - %s is not named <name>%s\n", path, SCENARIO_SUFFIX);
        return 1;
    }
    if (!scenario_dir(path, dir, sizeof(dir))) {
        (void)fprintf(stderr, "scenario: FAIL - the directory of %s does not fit\n", path);
        return 1;
    }
    if (!scenario_read(path, &scenario)) {
        (void)fprintf(stderr, "scenario: FAIL - the inputs of %s are not read\n", path);
        return 1;
    }
    if (scenario_give(machine, name, &scenario) != 0) {
        return 1;
    }
    return run_trace_holds_to_the_recorded_run_in(dir, name);
}

// Hold `machine` to each scenario the program was given, which `writer` says
// how to write where it was given none. 0 when every run holds.
static inline int each_scenario_is_its_run(const scenario_machine_t *machine, int argc, char **argv,
                                           const char *writer) {
    if (argc < 2) {
        (void)fprintf(stderr, "scenario: FAIL - no scenario was given: %s, and configure again\n", writer);
        return 1;
    }
    int bad = 0;
    for (int i = 1; i < argc; ++i) {
        bad |= scenario_is_its_run(machine, argv[i]);
    }
    return bad;
}

#endif
