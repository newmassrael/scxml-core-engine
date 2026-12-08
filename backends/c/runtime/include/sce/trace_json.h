/*
 * SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
 * SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
 *
 * A run a C11 machine told its trace port (`sce/trace_port.h`), written in the
 * one run trace format every lane writes (docs/adr/0115, D4 and D8;
 * `tests/forge/conformance/run_trace.schema.json`, read by sce-build's
 * `run_trace`), which `sce-codegen formal traces` judges against the model a
 * traces manifest names.
 *
 * The text is laid out as the Rust runtime's `trace_port::RunTrace` writes it:
 * the version, the lane and the steps, one step to a line, each with the fields
 * its kind says in the order the format lists them. So two lanes' runs of one
 * document differ, line for line, only where the runs do.
 *
 * It writes through the saved state's JSON writer (`sce/saved_json.h`), whose
 * escapes are the one set every engine writes, into a buffer the host owns, and
 * counts what did not fit: a run written into no buffer is measured. Hosted, as
 * that writer is, so a machine's core never includes it (docs/adr/0110, D2).
 *
 * What a step says of the data (docs/adr/0156, D17) is in the saved form
 * (`sce/saved_values.h`): the data of the event it took, the JSON its delivery
 * carried written again compactly, the arguments of each call it made, and the
 * variables once it is over, which the machine's saved unit writes
 * (`<prefix><name>_trace_datamodel`) and a host hands the writer with the
 * machine its hook is handed. A machine that has none says null.
 */
#ifndef SCE_TRACE_JSON_H
#define SCE_TRACE_JSON_H

#include <stdbool.h>
#include <stddef.h>

#include "sce/saved_json.h"
#include "sce/saved_values.h"
#include "sce/trace_port.h"

#ifdef __cplusplus
extern "C" {
#endif

static inline void sce_trace_json_names_(sce_jw_t *w, const char *field, const char *const *names, size_t count) {
    sce_jw_raw(w, ", ");
    sce_jw_string(w, field);
    sce_jw_raw(w, ": [");
    for (size_t at = 0u; at < count; ++at) {
        if (at > 0u) {
            sce_jw_raw(w, ", ");
        }
        sce_jw_string(w, names[at]);
    }
    sce_jw_raw(w, "]");
}

/* A writer of the variables of `machine` as a saved state writes them, one
 * object (docs/adr/0156, D17): a machine's `<prefix><name>_trace_datamodel`,
 * which its saved unit defines when a saved state holds its state. */
typedef void (*sce_trace_json_datamodel_fn)(sce_jw_t *w, const void *machine);

/* The data an event step's delivery carried, `data`: the JSON value it is,
 * written again, or null for a delivery that carried none. A text that is no
 * JSON is written as the string it is, a text, which the judge holds to the
 * type the model gives the event's data, one value (docs/adr/0156, the
 * amendment of 2026-12-09): the step says what came, and does not guess at
 * what was meant. */
static inline void sce_trace_json_data_(sce_jw_t *w, const char *data) {
    if (data == NULL || data[0] == '\0') {
        sce_jw_null(w);
        return;
    }
    sce_jv_t value;
    if (sce_json_parse(data, strlen(data), &value, NULL)) {
        sce_jw_value(w, value);
    } else {
        sce_jw_string(w, data);
    }
}

/* `argument`'s value in the saved form, its text read from `step`. */
static inline void sce_trace_json_argument_(sce_jw_t *w, const sce_trace_step_t *step,
                                            const sce_trace_argument_t *argument) {
    switch (argument->kind) {
    case SCE_TRACE_VALUE_NULL:
        sce_jw_null(w);
        break;
    case SCE_TRACE_VALUE_BOOL:
        sce_saved_write_bool(w, argument->as.b);
        break;
    case SCE_TRACE_VALUE_INT:
        sce_jw_int(w, argument->as.i);
        break;
    case SCE_TRACE_VALUE_UINT:
        sce_jw_uint(w, argument->as.u);
        break;
    case SCE_TRACE_VALUE_INT64:
        sce_saved_write_int64(w, argument->as.i);
        break;
    case SCE_TRACE_VALUE_UINT64:
        sce_saved_write_uint64(w, argument->as.u);
        break;
    case SCE_TRACE_VALUE_REAL:
        sce_saved_write_float64(w, argument->as.real);
        break;
    case SCE_TRACE_VALUE_TEXT:
        sce_jw_string_n(w, step->texts + argument->as.span.at, argument->as.span.len);
        break;
    case SCE_TRACE_VALUE_BYTES:
        sce_saved_write_bytes(w, (const uint8_t *)(step->texts + argument->as.span.at), argument->as.span.len);
        break;
    }
}

/* `step` as one object of the run trace format: the fields its kind says, in
 * the order the format lists them, then the variables `datamodel` writes of
 * `machine` (null with no writer) and the calls the step made. False, and
 * nothing written, for a step that lost a name, a call or an argument
 * (`lost`), which is not the step the machine took. */
static inline bool sce_trace_json_step_of(sce_jw_t *w, const sce_trace_step_t *step,
                                          sce_trace_json_datamodel_fn datamodel, const void *machine) {
    if (step->lost) {
        return false;
    }
    sce_jw_raw(w, "{\"kind\": ");
    sce_jw_string(w, sce_trace_kind_name(step->kind));
    switch (step->kind) {
    case SCE_TRACE_START:
        sce_trace_json_names_(w, "entered", step->entered, step->entered_count);
        sce_trace_json_names_(w, "configuration", step->configuration, step->configuration_count);
        break;
    case SCE_TRACE_EVENTLESS:
    case SCE_TRACE_INTERNAL:
    case SCE_TRACE_EXTERNAL:
        if (step->kind != SCE_TRACE_EVENTLESS) {
            sce_jw_raw(w, ", \"event\": ");
            sce_jw_string(w, step->event != NULL ? step->event : "");
            sce_jw_raw(w, ", \"data\": ");
            sce_trace_json_data_(w, step->data);
        }
        sce_jw_raw(w, ", \"fired\": [");
        for (size_t at = 0u; at < step->fired_count; ++at) {
            if (at > 0u) {
                sce_jw_raw(w, ", ");
            }
            sce_jw_raw(w, "{\"source\": ");
            sce_jw_string(w, step->fired[at].source);
            sce_jw_raw(w, ", \"index\": ");
            sce_jw_uint(w, step->fired[at].index);
            sce_jw_raw(w, "}");
        }
        sce_jw_raw(w, "]");
        sce_trace_json_names_(w, "exited", step->exited, step->exited_count);
        sce_trace_json_names_(w, "entered", step->entered, step->entered_count);
        sce_trace_json_names_(w, "configuration", step->configuration, step->configuration_count);
        break;
    case SCE_TRACE_STOP:
        sce_trace_json_names_(w, "exited", step->exited, step->exited_count);
        sce_jw_raw(w, ", \"outcome\": ");
        if (step->outcome != NULL) {
            sce_jw_string(w, step->outcome);
        } else {
            sce_jw_null(w);
        }
        break;
    }
    sce_jw_raw(w, ", \"datamodel\": ");
    if (datamodel != NULL) {
        datamodel(w, machine);
    } else {
        sce_jw_null(w);
    }
    sce_jw_raw(w, ", \"called\": [");
    for (size_t at = 0u; at < step->called_count; ++at) {
        const sce_trace_call_t *call = &step->called[at];
        if (at > 0u) {
            sce_jw_raw(w, ", ");
        }
        sce_jw_raw(w, "{\"name\": ");
        sce_jw_string(w, call->name);
        sce_jw_raw(w, ", \"arguments\": ");
        if (call->takes_arguments) {
            sce_jw_begin_object(w);
            for (size_t k = call->first; k < call->first + call->count; ++k) {
                sce_jw_key(w, step->arguments[k].name);
                sce_trace_json_argument_(w, step, &step->arguments[k]);
            }
            sce_jw_end_object(w);
        } else {
            sce_jw_null(w);
        }
        sce_jw_raw(w, "}");
    }
    sce_jw_raw(w, "]}");
    return true;
}

/* `step` as `sce_trace_json_step_of` writes it, of a machine that writes no
 * variables, whose every step says the datamodel null. */
static inline bool sce_trace_json_step(sce_jw_t *w, const sce_trace_step_t *step) {
    return sce_trace_json_step_of(w, step, NULL, NULL);
}

/* A run being written: the text so far, how many steps it holds, and whether a
 * step could not be written. */
typedef struct sce_trace_json_run_s {
    sce_jw_t w;
    size_t steps;
    bool lost;
} sce_trace_json_run_t;

/* Begin a run's text in `buf` (`cap` bytes, or NULL to measure it): its version
 * and its lane, and the steps to follow. */
static inline void sce_trace_json_run_begin(sce_trace_json_run_t *run, char *buf, size_t cap) {
    sce_jw_init(&run->w, buf, cap);
    run->steps = 0u;
    run->lost = false;
    sce_jw_raw(&run->w, "{\n  \"version\": ");
    sce_jw_uint(&run->w, SCE_TRACE_FORMAT_VERSION);
    sce_jw_raw(&run->w, ",\n  \"lane\": ");
    sce_jw_string(&run->w, SCE_TRACE_LANE);
    sce_jw_raw(&run->w, ",\n  \"steps\": [");
}

/* Write `step` after the steps written before it, on a line of its own, with
 * the variables `datamodel` writes of `machine` (null with no writer). A step
 * that lost a name is not written, and the run is then refused by
 * `sce_trace_json_run_end`. */
static inline void sce_trace_json_run_step_of(sce_trace_json_run_t *run, const sce_trace_step_t *step,
                                              sce_trace_json_datamodel_fn datamodel, const void *machine) {
    if (step->lost) {
        run->lost = true;
        return;
    }
    sce_jw_raw(&run->w, run->steps == 0u ? "\n    " : ",\n    ");
    (void)sce_trace_json_step_of(&run->w, step, datamodel, machine);
    ++run->steps;
}

/* `sce_trace_json_run_step_of` for a machine that writes no variables. */
static inline void sce_trace_json_run_step(sce_trace_json_run_t *run, const sce_trace_step_t *step) {
    sce_trace_json_run_step_of(run, step, NULL, NULL);
}

/* End the run's text and terminate it. True when the whole run was written and
 * fit; false when a step was lost, or when the buffer is short, which is then
 * one of `run->w.len + 1` bytes to write it again into. */
static inline bool sce_trace_json_run_end(sce_trace_json_run_t *run) {
    sce_jw_raw(&run->w, run->steps == 0u ? "]\n}\n" : "\n  ]\n}\n");
    return sce_jw_finish(&run->w) && !run->lost;
}

#ifdef __cplusplus
}
#endif

#endif /* SCE_TRACE_JSON_H */
