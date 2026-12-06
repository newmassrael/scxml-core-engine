/*
 * SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
 * SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
 *
 * The trace port of a C11 machine: what a run tells a host of each step
 * Appendix D takes, so the run can be judged a behaviour of the document's
 * model (docs/adr/0115, D4 and D8).
 *
 * A step is the start of the interpreter, a microstep on eventless transitions,
 * the taking of an internal or an external event (with the microstep it
 * selects, or none), or the exit of the interpreter: the steps
 * `docs/formal/AppendixD.tla` names `Start`, `Eventless`, `Internal`,
 * `External` and `Stop`. Each is told once it is over, with what its record
 * `told` holds there: the transitions it took by their rows, the states it
 * exited in the order it exited them, the states it entered in the order it
 * entered them, and the configuration it left, or, for a stop, the top-level
 * `<final>` the run ended in.
 *
 * Beside them a step says the data the model holds (docs/adr/0156, D17): the
 * data the event an event step took carried (`data`), and the calls of the
 * host the step made (`called`), each act by its name with its arguments, kept
 * here as values, so a text an argument lends the call is copied. The variables
 * once the step is over are the machine's, which the host's writer reads at the
 * call that hands the step over (`sce/trace_json.h`, `<prefix><name>_trace_datamodel`
 * of a machine whose state a saved state holds), where it reads them after the
 * step.
 *
 * A machine tells its steps only when its build asks for it
 * (`<PREFIX><NAME>_TRACE_PORT`, whose default is `SCE_TRACE_PORT` in
 * `sce/types.h`, 0 unless set). On, the machine holds a recorder below, opens a
 * step where Appendix D begins it, adds each transition, exit and entry as it
 * takes it, and hands the step to `<prefix><name>_trace_step`, which the host
 * defines, when it is over. Off, the preprocessor leaves nothing of it in the
 * machine. The port reads and is never asked anything, so a machine that tells
 * its steps takes the steps one that does not takes.
 *
 * What a step names is the run trace format's (`tests/forge/conformance/
 * run_trace.schema.json`, read by sce-build's `run_trace`), and
 * `sce/trace_json.h` writes it in that format, which `sce-codegen formal
 * traces` judges. An event from outside, and a delayed send that comes due, are
 * steps of the environment and not of the interpreter (AppendixD's `Arrive` and
 * `Due`): the machine cannot tell where an event on its external queue came
 * from, and the external step that takes it names it.
 *
 * The cross-language sibling is the Rust runtime's `trace_port` module (feature
 * `trace-port`). Header-only and allocation-free, and freestanding: a machine's
 * core includes it (docs/adr/0110, D1), and the writer, which is hosted, is
 * `sce/trace_json.h`.
 */
#ifndef SCE_TRACE_PORT_H
#define SCE_TRACE_PORT_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* The version of the run trace format this port's steps are written in, the
 * `TRACE_FORMAT_VERSION` its reader in sce-build checks: 3, which reads the
 * steps of a door's tables beside a run's (docs/adr/0111, D3); this port
 * writes none. */
#define SCE_TRACE_FORMAT_VERSION 3u

/* The lane this runtime is, as a run trace names it. */
#define SCE_TRACE_LANE "c11"

/* The most names one list of a step holds. A configuration is a bitmap of 32
 * states on this backend (the generated header refuses a document of more), a
 * step exits and enters each state at most once, and its microstep takes at
 * most one transition per active atomic state, so no list of a step of any
 * machine of this backend names more. A machine that tells its steps holds
 * itself to the bound at compile time. */
#define SCE_TRACE_MAX_NAMES 32u

/* The most calls of the host one step says, the most arguments all of them
 * hold, and the bytes of the texts and byte strings among those arguments,
 * which the recorder keeps a copy of. A step past one of them is lost, as a
 * step past SCE_TRACE_MAX_NAMES is: a build whose steps call more, or with
 * longer texts, sets them higher. */
#ifndef SCE_TRACE_MAX_CALLS
#define SCE_TRACE_MAX_CALLS 32u
#endif
#ifndef SCE_TRACE_MAX_ARGUMENTS
#define SCE_TRACE_MAX_ARGUMENTS 64u
#endif
#ifndef SCE_TRACE_TEXT_BYTES
#define SCE_TRACE_TEXT_BYTES 1024u
#endif

/* Which step of Appendix D a step is. */
typedef enum sce_trace_kind_e {
    /* AppendixD's `Start`: the entry into the initial configuration. */
    SCE_TRACE_START = 0,
    /* AppendixD's `Eventless`: a microstep on eventless transitions. */
    SCE_TRACE_EVENTLESS,
    /* AppendixD's `Internal`: an event taken off the internal queue, and the
     * microstep it selects, if it selects one. */
    SCE_TRACE_INTERNAL,
    /* AppendixD's `External`: an event taken off the external queue, and the
     * microstep it selects, if it selects one. */
    SCE_TRACE_EXTERNAL,
    /* AppendixD's `Stop`: every state still active exited. */
    SCE_TRACE_STOP
} sce_trace_kind_t;

/* The step's name in the run trace format. */
static inline const char *sce_trace_kind_name(sce_trace_kind_t kind) {
    switch (kind) {
    case SCE_TRACE_START:
        return "start";
    case SCE_TRACE_EVENTLESS:
        return "eventless";
    case SCE_TRACE_INTERNAL:
        return "internal";
    case SCE_TRACE_EXTERNAL:
        return "external";
    case SCE_TRACE_STOP:
        return "stop";
    }
    return "";
}

/* A transition a step took, by the pair its row of the emitted transition table
 * is named by (docs/adr/0089): the state it is written in, by its id, and its
 * position among that state's own transitions in document order, from 0. */
typedef struct sce_trace_fired_s {
    const char *source;
    uint32_t index;
} sce_trace_fired_t;

/* What an argument of a call holds, by the form the saved state writes it in
 * (`schemas/sce-saved-state.v4.schema.json`): an integer of up to 32 bits as a
 * number, a 64-bit one as the text of its digits, a real as the number text
 * every engine writes, a text, a byte string as its Latin-1 text, and an
 * absent optional as null. */
typedef enum sce_trace_value_kind_e {
    SCE_TRACE_VALUE_NULL = 0,
    SCE_TRACE_VALUE_BOOL,
    SCE_TRACE_VALUE_INT,
    SCE_TRACE_VALUE_UINT,
    SCE_TRACE_VALUE_INT64,
    SCE_TRACE_VALUE_UINT64,
    SCE_TRACE_VALUE_REAL,
    SCE_TRACE_VALUE_TEXT,
    SCE_TRACE_VALUE_BYTES
} sce_trace_value_kind_t;

/* One argument of a call: the parameter it is given to and its value. A text
 * or a byte string is the span `[at, at + len)` of the step's `texts`. */
typedef struct sce_trace_argument_s {
    const char *name;
    sce_trace_value_kind_t kind;

    union {
        bool b;
        int64_t i;
        uint64_t u;
        double real;

        struct {
            size_t at;
            size_t len;
        } span;
    } as;
} sce_trace_argument_t;

/* One call of the host a step made: the act by its name, and its arguments,
 * the `count` of the step's `arguments` from `first` on. An act that takes no
 * argument says none (`takes_arguments` false), which the format writes as
 * null, and one that takes some says them as one object. */
typedef struct sce_trace_call_s {
    const char *name;
    bool takes_arguments;
    size_t first;
    size_t count;
} sce_trace_call_t;

/* One step a run took, as the host is told it.
 *
 * Each kind says what the run trace format asks of it and no more: a start what
 * it entered and the configuration; a microstep, eventless or on an event, what
 * it took, exited and entered and the configuration; an event step the event
 * too; a stop what it exited and the top-level final state the run ended in,
 * or NULL. What a kind does not say is empty. Every text a step names is the
 * machine's and valid for the length of the call that hands the step over: a
 * host that keeps a step past it keeps its own copy. */
typedef struct sce_trace_step_s {
    sce_trace_kind_t kind;
    /* The name of the event an internal or external step took, as `_event.name`
     * holds it while it is taken: the whole name it was raised or sent under,
     * not the event of the document a door resolved it to; NULL otherwise. */
    const char *event;
    /* The data the event an internal or external step took carried, as the
     * text it was delivered with, for an event whose data the document's model
     * gives a type (docs/adr/0156, D17); NULL for any other, and for every
     * other kind. */
    const char *data;
    /* The transitions the step's microstep took, in the order they were selected. */
    sce_trace_fired_t fired[SCE_TRACE_MAX_NAMES];
    size_t fired_count;
    /* The states exited, in the order they were exited. */
    const char *exited[SCE_TRACE_MAX_NAMES];
    size_t exited_count;
    /* The states entered, in the order they were entered. */
    const char *entered[SCE_TRACE_MAX_NAMES];
    size_t entered_count;
    /* The configuration the step left, in document order; empty for a stop. */
    const char *configuration[SCE_TRACE_MAX_NAMES];
    size_t configuration_count;
    /* The top-level `<final>` a stop ended the run in, or NULL. */
    const char *outcome;
    /* The calls of the host the step made, in the order made, and the
     * arguments they hold, in that order too. */
    sce_trace_call_t called[SCE_TRACE_MAX_CALLS];
    size_t called_count;
    sce_trace_argument_t arguments[SCE_TRACE_MAX_ARGUMENTS];
    size_t arguments_count;
    /* The bytes of the texts and byte strings the arguments hold, copied when
     * the call was made, since what a call lends lives no longer than it. */
    char texts[SCE_TRACE_TEXT_BYTES];
    size_t texts_len;
    /* A list was told more names than it holds, or more calls, arguments or
     * bytes of text than the recorder keeps, so the step is not whole and is
     * written by no writer. A machine's compile-time bound keeps a list of names
     * within its bound; the build's bounds above keep the calls within theirs. */
    bool lost;
} sce_trace_step_t;

/* The step being told. A step is opened where Appendix D begins it and closed
 * where it ends; the transitions, exits and entries between are added to it as
 * the machine takes each. Nothing is added while no step is open, so an exit or
 * an entry that is no part of a step (a restore setting a configuration) is
 * told to no one. Zeroed, it holds no open step. */
typedef struct sce_trace_recorder_s {
    sce_trace_step_t step;
    bool open;
} sce_trace_recorder_t;

/* Open a step of `kind`, which took the event named `event` when it is an event
 * step (NULL otherwise), in place of any step left open. */
static inline void sce_trace_begin(sce_trace_recorder_t *recorder, sce_trace_kind_t kind, const char *event) {
    sce_trace_step_t *step = &recorder->step;
    step->kind = kind;
    step->event = event;
    step->data = NULL;
    step->fired_count = 0u;
    step->exited_count = 0u;
    step->entered_count = 0u;
    step->configuration_count = 0u;
    step->outcome = NULL;
    step->called_count = 0u;
    step->arguments_count = 0u;
    step->texts_len = 0u;
    step->lost = false;
    recorder->open = true;
}

/* Whether a step is being told. */
static inline bool sce_trace_is_open(const sce_trace_recorder_t *recorder) {
    return recorder->open;
}

/* Add `name` at the end of one list of the open step, or mark the step lost
 * when the list is full. */
static inline void sce_trace_add_name_(sce_trace_recorder_t *recorder, const char **list, size_t *count,
                                       const char *name) {
    if (!recorder->open) {
        return;
    }
    if (*count >= (size_t)SCE_TRACE_MAX_NAMES) {
        recorder->step.lost = true;
        return;
    }
    list[*count] = name;
    ++*count;
}

/* The open step's microstep takes the transition written `index`-th in the
 * state named `source`. */
static inline void sce_trace_fired(sce_trace_recorder_t *recorder, const char *source, uint32_t index) {
    sce_trace_step_t *step = &recorder->step;
    if (!recorder->open) {
        return;
    }
    if (step->fired_count >= (size_t)SCE_TRACE_MAX_NAMES) {
        step->lost = true;
        return;
    }
    step->fired[step->fired_count].source = source;
    step->fired[step->fired_count].index = index;
    ++step->fired_count;
}

/* The open step exits the state named `state`. */
static inline void sce_trace_exited(sce_trace_recorder_t *recorder, const char *state) {
    sce_trace_add_name_(recorder, recorder->step.exited, &recorder->step.exited_count, state);
}

/* The open step enters the state named `state`. */
static inline void sce_trace_entered(sce_trace_recorder_t *recorder, const char *state) {
    sce_trace_add_name_(recorder, recorder->step.entered, &recorder->step.entered_count, state);
}

/* The state named `state` is active once the open step is over. */
static inline void sce_trace_configuration(sce_trace_recorder_t *recorder, const char *state) {
    sce_trace_add_name_(recorder, recorder->step.configuration, &recorder->step.configuration_count, state);
}

/* The open stop ended the run in the top-level `<final>` named `outcome`, or in
 * none when it is NULL. */
static inline void sce_trace_outcome(sce_trace_recorder_t *recorder, const char *outcome) {
    if (recorder->open) {
        recorder->step.outcome = outcome;
    }
}

/* The event the open step takes carried `data`, the text it was delivered
 * with, or none when it is NULL (docs/adr/0156, D17). */
static inline void sce_trace_data(sce_trace_recorder_t *recorder, const char *data) {
    if (recorder->open) {
        recorder->step.data = data;
    }
}

/* The open step calls the act named `name` of the host, which takes arguments
 * when `takes_arguments` is true: the arguments told next are this call's. */
static inline void sce_trace_called(sce_trace_recorder_t *recorder, const char *name, bool takes_arguments) {
    sce_trace_step_t *step = &recorder->step;
    if (!recorder->open) {
        return;
    }
    if (step->called_count >= (size_t)SCE_TRACE_MAX_CALLS) {
        step->lost = true;
        return;
    }
    sce_trace_call_t *call = &step->called[step->called_count];
    call->name = name;
    call->takes_arguments = takes_arguments;
    call->first = step->arguments_count;
    call->count = 0u;
    ++step->called_count;
}

/* The place of the next argument of the call told last, its parameter `name`
 * and its `kind` written, or NULL, the step lost, when it holds no more or no
 * call was told. */
static inline sce_trace_argument_t *sce_trace_argument_(sce_trace_recorder_t *recorder, const char *name,
                                                        sce_trace_value_kind_t kind) {
    sce_trace_step_t *step = &recorder->step;
    if (!recorder->open || step->lost) {
        return NULL;
    }
    if (step->called_count == 0u || step->arguments_count >= (size_t)SCE_TRACE_MAX_ARGUMENTS) {
        step->lost = true;
        return NULL;
    }
    sce_trace_argument_t *argument = &step->arguments[step->arguments_count];
    argument->name = name;
    argument->kind = kind;
    ++step->arguments_count;
    ++step->called[step->called_count - 1u].count;
    return argument;
}

/* The argument `name` of the call told last is absent. */
static inline void sce_trace_argument_null(sce_trace_recorder_t *recorder, const char *name) {
    (void)sce_trace_argument_(recorder, name, SCE_TRACE_VALUE_NULL);
}

/* The argument `name` of the call told last is `value`. */
static inline void sce_trace_argument_bool(sce_trace_recorder_t *recorder, const char *name, bool value) {
    sce_trace_argument_t *argument = sce_trace_argument_(recorder, name, SCE_TRACE_VALUE_BOOL);
    if (argument != NULL) {
        argument->as.b = value;
    }
}

/* The argument `name` of the call told last is `value`, a signed integer of up
 * to 32 bits. */
static inline void sce_trace_argument_int(sce_trace_recorder_t *recorder, const char *name, int64_t value) {
    sce_trace_argument_t *argument = sce_trace_argument_(recorder, name, SCE_TRACE_VALUE_INT);
    if (argument != NULL) {
        argument->as.i = value;
    }
}

/* The argument `name` of the call told last is `value`, an unsigned integer of
 * up to 32 bits. */
static inline void sce_trace_argument_uint(sce_trace_recorder_t *recorder, const char *name, uint64_t value) {
    sce_trace_argument_t *argument = sce_trace_argument_(recorder, name, SCE_TRACE_VALUE_UINT);
    if (argument != NULL) {
        argument->as.u = value;
    }
}

/* The argument `name` of the call told last is `value`, a signed 64-bit integer. */
static inline void sce_trace_argument_int64(sce_trace_recorder_t *recorder, const char *name, int64_t value) {
    sce_trace_argument_t *argument = sce_trace_argument_(recorder, name, SCE_TRACE_VALUE_INT64);
    if (argument != NULL) {
        argument->as.i = value;
    }
}

/* The argument `name` of the call told last is `value`, an unsigned 64-bit
 * integer. */
static inline void sce_trace_argument_uint64(sce_trace_recorder_t *recorder, const char *name, uint64_t value) {
    sce_trace_argument_t *argument = sce_trace_argument_(recorder, name, SCE_TRACE_VALUE_UINT64);
    if (argument != NULL) {
        argument->as.u = value;
    }
}

/* The argument `name` of the call told last is `value`, a real; a 32-bit one is
 * told as the 64-bit real it widens to, which is exact. */
static inline void sce_trace_argument_real(sce_trace_recorder_t *recorder, const char *name, double value) {
    sce_trace_argument_t *argument = sce_trace_argument_(recorder, name, SCE_TRACE_VALUE_REAL);
    if (argument != NULL) {
        argument->as.real = value;
    }
}

/* Keep a copy of the `len` bytes at `bytes` in the open step's texts, as the
 * span of `argument`, or lose the step when they do not fit. */
static inline void sce_trace_keep_(sce_trace_recorder_t *recorder, sce_trace_argument_t *argument, const char *bytes,
                                   size_t len) {
    sce_trace_step_t *step = &recorder->step;
    if (len > (size_t)SCE_TRACE_TEXT_BYTES - step->texts_len) {
        step->lost = true;
        return;
    }
    for (size_t at = 0u; at < len; ++at) {
        step->texts[step->texts_len + at] = bytes[at];
    }
    argument->as.span.at = step->texts_len;
    argument->as.span.len = len;
    step->texts_len += len;
}

/* The argument `name` of the call told last is the text `value`, terminated,
 * which the step keeps a copy of. */
static inline void sce_trace_argument_text(sce_trace_recorder_t *recorder, const char *name, const char *value) {
    sce_trace_argument_t *argument = sce_trace_argument_(recorder, name, SCE_TRACE_VALUE_TEXT);
    if (argument != NULL) {
        size_t len = 0u;
        while (value[len] != '\0') {
            ++len;
        }
        sce_trace_keep_(recorder, argument, value, len);
    }
}

/* The argument `name` of the call told last is the `len` bytes at `value`,
 * which the step keeps a copy of. */
static inline void sce_trace_argument_bytes(sce_trace_recorder_t *recorder, const char *name, const uint8_t *value,
                                            size_t len) {
    sce_trace_argument_t *argument = sce_trace_argument_(recorder, name, SCE_TRACE_VALUE_BYTES);
    if (argument != NULL) {
        sce_trace_keep_(recorder, argument, (const char *)value, len);
    }
}

/* Close the open step and hand it back, to be told to the host; NULL when no
 * step was open. */
static inline const sce_trace_step_t *sce_trace_close(sce_trace_recorder_t *recorder) {
    if (!recorder->open) {
        return NULL;
    }
    recorder->open = false;
    return &recorder->step;
}

#ifdef __cplusplus
}
#endif

#endif /* SCE_TRACE_PORT_H */
