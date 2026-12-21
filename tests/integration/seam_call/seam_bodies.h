// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// docs/adr/0170, the amendment for a C++ machine that calls a seam: the
// deployments of the seams stock, label and meter that the C++ machines shop,
// desk and gauge are run over (integration/AStatechartCallsASeamTest.cpp). A deployment is a
// body of the seam, the world below it, the clock its calls are timed by and
// the checked caller over the three, which only C completes: the C source
// beside this header (seam_bodies.c) holds them and defines the entries the
// machines call, and a C++ host is handed the caller as a pointer it never
// reads through. The bodies and worlds are the ones the C11 lane's driver runs
// (backends/c/tests/integration/test_a_statechart_calls_a_seam.c).

#ifndef SCE_TESTS_INTEGRATION_SEAM_CALL_SEAM_BODIES_H
#define SCE_TESTS_INTEGRATION_SEAM_CALL_SEAM_BODIES_H

#include <stddef.h>
#include <stdint.h>

#ifndef __cplusplus
#include <stdbool.h>
#endif

#ifdef __cplusplus
extern "C" {
#endif

// The checked callers, as the seams' C11 headers complete them and a C++
// machine declares them.
struct stock_caller;
struct label_caller;
struct meter_caller;

// ── The seam stock ───────────────────────────────────────────────────

// A body of stock over a shelf, each call timed by a clock that moves
// clock_step microseconds each time it is read.
typedef struct seam_stock_deployment seam_stock_deployment_t;

// A deployment whose shelf holds on_hand items. A body that is overreaching
// answers one more than the shelf gave it, which breaks the postcondition of
// reserve. NULL where the program has no memory for it.
seam_stock_deployment_t *seam_stock_deploy(bool overreaching, uint16_t on_hand, uint64_t clock_step);

// The checked caller of the deployment, never NULL.
struct stock_caller *seam_stock_caller(seam_stock_deployment_t *deployment);

// What the shelf holds now.
uint16_t seam_stock_on_hand(const seam_stock_deployment_t *deployment);

void seam_stock_retire(seam_stock_deployment_t *deployment);

// ── The seam label ───────────────────────────────────────────────────

// How a body of label answers.
typedef enum {
    // It keeps the contract.
    SEAM_LABEL_KEEPS = 0,
    // It answers an empty title after the printer ran, which breaks the
    // postcondition of title.
    SEAM_LABEL_UNTITLED = 1,
    // It answers a scanned code of more bytes than the code's type holds,
    // which no contract of scan reads and no machine holds.
    SEAM_LABEL_OVERLONG = 2
} seam_label_body_t;

// A body of label over an office: a printer that titles a name with the
// length of its code, a reader that answers SEAM_LABEL_READ_CODE for every
// name, and a cabinet.
typedef struct seam_label_deployment seam_label_deployment_t;

// The code the reader answers: a byte past ASCII and a zero byte, which no
// text holds where they stand.
#define SEAM_LABEL_READ_CODE_LEN 3u
extern const uint8_t SEAM_LABEL_READ_CODE[SEAM_LABEL_READ_CODE_LEN];

// NULL where the program has no memory for it.
seam_label_deployment_t *seam_label_deploy(seam_label_body_t body, uint64_t clock_step);

// The checked caller of the deployment, never NULL.
struct label_caller *seam_label_caller(seam_label_deployment_t *deployment);

// How many times the printer ran, and the name and the code it was last handed:
// the code's bytes through `code`, and their count.
unsigned seam_label_prints(const seam_label_deployment_t *deployment);
const char *seam_label_printed_name(const seam_label_deployment_t *deployment);
size_t seam_label_printed_code(const seam_label_deployment_t *deployment, const uint8_t **code);

// How many times the cabinet was filed into, and the title and the code it was
// last handed.
unsigned seam_label_files(const seam_label_deployment_t *deployment);
const char *seam_label_filed_title(const seam_label_deployment_t *deployment);
size_t seam_label_filed_code(const seam_label_deployment_t *deployment, const uint8_t **code);

void seam_label_retire(seam_label_deployment_t *deployment);

// ── The seam meter ───────────────────────────────────────────────────

// How a body of meter answers tagged (docs/adr/0212, the order of work,
// step 6).
typedef enum {
    // It answers SEAM_METER_SEAL.
    SEAM_METER_SEALS = 0,
    // It answers no seal.
    SEAM_METER_ABSENT = 1,
    // It answers a present seal of no byte, which breaks the postcondition of
    // tagged.
    SEAM_METER_EMPTY = 2,
    // It answers a present seal of more bytes than its type holds, which no
    // contract of tagged reads and no machine holds.
    SEAM_METER_OVERLONG = 3
} seam_meter_body_t;

// A body of meter over a cabinet that files the seal stamp is given.
typedef struct seam_meter_deployment seam_meter_deployment_t;

// The seal a body that keeps the contract answers: a zero byte and a byte past
// ASCII, which no text holds where they stand.
#define SEAM_METER_SEAL_LEN 3u
extern const uint8_t SEAM_METER_SEAL[SEAM_METER_SEAL_LEN];

// NULL where the program has no memory for it.
seam_meter_deployment_t *seam_meter_deploy(seam_meter_body_t body);

// The checked caller of the deployment, never NULL.
struct meter_caller *seam_meter_caller(seam_meter_deployment_t *deployment);

// How many times the cabinet was filed into, and whether the last seal it was
// handed was present, with its bytes through `seal` and their count.
unsigned seam_meter_files(const seam_meter_deployment_t *deployment);
bool seam_meter_filed(const seam_meter_deployment_t *deployment, const uint8_t **seal, size_t *len);

void seam_meter_retire(seam_meter_deployment_t *deployment);

#ifdef __cplusplus
}
#endif

#endif  // SCE_TESTS_INTEGRATION_SEAM_CALL_SEAM_BODIES_H
