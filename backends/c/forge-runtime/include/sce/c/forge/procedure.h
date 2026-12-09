/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael */

/*
 * SCE Forge — runtime types for Level-2 procedure state machines (C11 backend).
 *
 * Generated procedure code uses these typedefs as the public API for
 * service handlers, helper closures, and run results. Mirrors the
 * cpp/Rust/Kotlin/Go/Python procedure runtimes so a 6-backend cross-
 * language conformance suite can compare byte-equal dispatched payloads
 * for any given fixture.
 *
 * Memory policy (see `backends/c/forge-runtime/CMakeLists.txt`):
 *   - No heap. The bytes container is a stack-bounded fixed-size struct
 *     with capacity `SCE_FORGE_BYTES_DEFAULT_MAX` (= 256 today). All
 *     instances copy by value; helpers and handlers receive const
 *     pointers and write through out-parameters. The cap is the
 *     contract; per-slot caps from `sce:max-size` annotations apply at
 *     runtime as length checks via the `error.execution` raise path.
 *   - No threads, no I/O, no globals. All state lives in a state struct
 *     passed explicitly through `<snake>_execute(handler, helpers..., args)`.
 */

#ifndef SCE_C_FORGE_PROCEDURE_H
#define SCE_C_FORGE_PROCEDURE_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "sce/c/forge/bytes.h" /* sce_forge_bytes_t (relocated to the shared bytes header) */
#include "sce/c/forge/limits.h"

#ifdef __cplusplus
extern "C" {
#endif

/* Service request dispatched by `<send sce:service=...>`. */
typedef struct {
    const char *service; /* sce:service — always present */
    bool has_subfunc;
    const char *subfunc; /* sce:subfunc — valid when has_subfunc */
    bool has_addr;
    const char *addr; /* sce:addr resolved to string */
    bool has_payload;
    sce_forge_bytes_t payload; /* sce:payload bytes — valid when has_payload */
} sce_forge_procedure_service_request_t;

/* Bytes a decimal integer address needs: the 20 digits of UINT64_MAX, or
 * the sign and 19 digits of INT64_MIN, and the terminator. */
#define SCE_FORGE_DECIMAL_MAX 21

/* `value` in decimal into `buf`, which holds at least
 * SCE_FORGE_DECIMAL_MAX bytes; returns `buf`. This is how an integer
 * `sce:addr` becomes the request's text address — the same text every
 * other backend sends (SCE_FORGE.md §4.5). Written out rather than
 * snprintf'd: this runtime does no I/O, and a printf family without 64-bit
 * conversions is common on the targets it serves (newlib-nano). */
static inline const char *sce_forge_decimal_u64(char *buf, uint64_t value) {
    char digits[SCE_FORGE_DECIMAL_MAX];
    size_t count = 0;
    do {
        digits[count++] = (char)('0' + (int)(value % 10u));
        value /= 10u;
    } while (value != 0u);
    size_t at = 0;
    while (count > 0u) {
        buf[at++] = digits[--count];
    }
    buf[at] = '\0';
    return buf;
}

/* `value` in decimal, with a leading '-' when negative; see
 * sce_forge_decimal_u64. The magnitude of INT64_MIN does not fit an
 * int64_t, so it is negated in unsigned arithmetic. */
static inline const char *sce_forge_decimal_i64(char *buf, int64_t value) {
    if (value >= 0) {
        return sce_forge_decimal_u64(buf, (uint64_t)value);
    }
    buf[0] = '-';
    (void)sce_forge_decimal_u64(buf + 1, (uint64_t)0 - (uint64_t)value);
    return buf;
}

/* Service response. `data` populates `_event.data` for subsequent
 * `<assign>` actions; `success` selects the `ok` vs `fail` event. */
typedef struct {
    bool success;
    sce_forge_bytes_t data;
} sce_forge_procedure_service_response_t;

/* Service handler signature. The handler receives the request and an
 * opaque `user_data` slot for the caller's context (e.g. transport
 * client). Must be set via `<snake>_execute()` before the procedure
 * runs; a NULL handler is a programmer error and the generated code
 * falls through to an uncompleted result. */
typedef sce_forge_procedure_service_response_t (*sce_forge_procedure_service_handler_t)(
    const sce_forge_procedure_service_request_t *req, void *user_data);

/* Done data parameter (one row of `<donedata><param>...`). The
 * generated code emits one static const array per `<final>` state
 * with done data; `<snake>_execute()` returns a pointer + count
 * pair. */
typedef struct {
    const char *name;
    const char *value;
} sce_forge_procedure_done_param_t;

/* Run result, mirroring cpp ProcedureRunResult. `done_data` points at a
 * static const array owned by the generated code; the caller must not
 * free it. */
typedef struct {
    bool completed;
    const char *final_state; /* "" when not completed */
    const sce_forge_procedure_done_param_t *done_data;
    size_t done_data_count;
} sce_forge_procedure_run_result_t;

/* Internal-event raise outcome from execute_transition_actions.
 * `raised = false` ⇒ normal flow; `raised = true` ⇒ run loop pumps
 * `event` back through process_transition for the source state. */
typedef struct {
    bool raised;
    int event;
} sce_forge_procedure_raise_t;

#ifdef __cplusplus
}
#endif

#endif /* SCE_C_FORGE_PROCEDURE_H */
