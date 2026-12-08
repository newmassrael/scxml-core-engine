// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The C11 program of the seam consumer: the deployment of the seam
// ../documents/dispenser.scxml, whose header sce_add_forge generated with the
// named bound label_max at 16 (LIMITS label_max=16, the probe `seam` of
// tests/install_tree_consumer). It completes the world below the seam, a
// hopper and a display, and makes the calls the statechart kiosk.scxml makes of
// the body cup_dispenser.c, each held to the contract the seam declares. It
// deploys the seam ../documents/receipt.scxml beside it the same way, a printer
// below the body receipt_printer.c, with the named bound code_max at 12: that
// header holds a byte string in the C forge runtime's representation, which an
// installed SCE ships under an include root of its own. The program runs no
// machine: it makes the calls itself and checks what a checked caller checks.
// A C11 machine that calls a seam through the checked caller of the seam's
// header (docs/adr/0170, the amendment for a C11 machine that calls a seam) is
// run by backends/c/tests/integration/test_a_statechart_calls_a_seam.c.

#include <stdio.h>
#include <string.h>

#include "cup_dispenser.h"
#include "receipt_printer.h"

// The deployment's number, not the 8 the document writes: a text of the bound
// is its bytes and the byte of its terminator.
_Static_assert(sizeof(dispenser_string_label_max_t) == 16 + 1, "LIMITS gives label_max 16");
// And 12 where the receipt's document writes 8: a byte string of the bound is
// its bytes and their count.
_Static_assert(sizeof(((receipt_bytes_code_max_t *)0)->data) == 12, "LIMITS gives code_max 12");

// The world below the seam: a hopper of cups, which releases up to what is
// wanted of it, and a display, which keeps the last label it showed and counts
// what it showed.
struct dispenser_world {
    uint16_t cups;
    dispenser_string_label_max_t shown;
    unsigned shows;
};

uint16_t dispenser_world_release(dispenser_world_t *world, uint16_t wanted) {
    uint16_t given = (uint16_t)(wanted < world->cups ? wanted : world->cups);
    world->cups = (uint16_t)(world->cups - given);
    return given;
}

void dispenser_world_show(dispenser_world_t *world, const dispenser_string_label_max_t *text) {
    world->shown = *text;
    world->shows += 1u;
}

// The world below the receipt: a printer, which keeps the last code it printed
// and counts what it printed.
struct receipt_world {
    receipt_bytes_code_max_t printed;
    unsigned prints;
};

void receipt_world_print(receipt_world_t *world, const receipt_bytes_code_max_t *bytes) {
    world->printed = *bytes;
    world->prints += 1u;
}

static int failures = 0;

static void check(int holds, const char *what) {
    if (!holds) {
        fprintf(stderr, "[seam-consumer-c11] FAILED: %s\n", what);
        failures += 1;
    }
}

int main(void) {
    dispenser_t body = {0};
    dispenser_world_t world = {.cups = 5};

    // dispense requires wanted > 0 and ensures result <= wanted.
    uint16_t wanted = 2;
    uint16_t got = dispenser_dispense(&body, &world, wanted);
    check(got <= wanted, "dispense answered more than was wanted");
    check(got == 2, "dispense did not answer the two the hopper held");
    check(world.cups == 3, "the hopper did not release the two wanted");

    // A hopper short of the want gives what it holds, which keeps the contract.
    wanted = 4;
    got = dispenser_dispense(&body, &world, wanted);
    check(got <= wanted, "a short dispense answered more than was wanted");
    check(got == 3, "a short dispense did not answer the three the hopper held");
    check(world.cups == 0, "the hopper kept a cup it was asked for");

    // announce requires len(name) > 0. Nine bytes fit the 16 the build gave
    // label_max, where the 8 the document wrote would have cut the label.
    dispenser_string_label_max_t label = dispenser_string_label_max_of("hot cocoa");
    check(strlen(label.data) > 0, "the label is empty");
    dispenser_announce(&body, &world, &label);
    check(world.shows == 1, "the display was not shown the label once");
    check(strcmp(world.shown.data, "hot cocoa") == 0, "the display did not show the whole label");

    check(dispenser_invariant(&body), "the body's invariant does not hold");

    // issue requires len(code) > 0. Ten bytes fit the 12 the build gave
    // code_max, where the 8 the document wrote would have cut the code; a zero
    // byte among them is a byte of the code, as it could not be of a text. The
    // view is the C forge runtime's, which the generated header includes.
    static const uint8_t receipt_code[10] = {0x52, 0x2d, 0x00, 0x31, 0x37, 0xff, 0x04, 0x09, 0x30, 0x7e};
    sce_forge_bytes_view_t view = {.data = receipt_code, .len = sizeof receipt_code};
    receipt_bytes_code_max_t code = receipt_bytes_code_max_of(view);
    check(code.len == sizeof receipt_code, "the code was cut below the bound the build gave it");

    receipt_t printer = {0};
    receipt_world_t till = {.prints = 0u};
    receipt_issue(&printer, &till, &code);
    check(till.prints == 1, "the printer was not handed the code once");
    check(till.printed.len == sizeof receipt_code && memcmp(till.printed.data, receipt_code, sizeof receipt_code) == 0,
          "the printer did not print the whole code");
    check(receipt_invariant(&printer), "the receipt body's invariant does not hold");

    if (failures != 0) {
        return 1;
    }
    printf("[seam-consumer-c11] PASS\n");
    return 0;
}
