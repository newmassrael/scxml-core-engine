// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// Bazel consumer probe of a C++ machine that calls a seam (docs/adr/0170, the
// amendment for a C++ machine that calls a seam; docs/adr/0111, the amendments
// of 2026-12-08). The machines shop, desk and gauge are generated as C++ and
// compiled here; the seams stock, label and meter they import are generated as
// C11 and compiled with their bodies as a C library (seam_bodies), which this
// program links. The program includes no header of the C11 lane: a machine
// declares the entries of the seams it imports, and the C library defines them.
//
// The runs and what each ends in are those of
// tests/integration/AStatechartCallsASeamTest.cpp, which says of each what
// makes it red. A run that ends otherwise is printed and the program exits 1.

#include "desk_sm.h"
#include "gauge_sm.h"
#include "seam/seam_bodies.h"
#include "shop_sm.h"

#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <memory>
#include <optional>
#include <string>
#include <vector>

namespace {

namespace G = ::SCE::Generated;

int failures = 0;

void expect(bool held, const char *run, const char *what) {
    if (!held) {
        std::fprintf(stderr, "seam_probe: %s: %s\n", run, what);
        ++failures;
    }
}

struct RetireStock {
    void operator()(seam_stock_deployment_t *deployment) const {
        seam_stock_retire(deployment);
    }
};

struct RetireLabel {
    void operator()(seam_label_deployment_t *deployment) const {
        seam_label_retire(deployment);
    }
};

/// The host of the machine shop: it answers the checked caller of the
/// deployment it was built over, and counts how often it was asked.
struct ShopHost : G::shop::ShopActions {
    explicit ShopHost(seam_stock_deployment_t *made) : deployment(made) {}

    ::stock_caller *stock() override {
        ++asked;
        return seam_stock_caller(deployment);
    }

    seam_stock_deployment_t *deployment;
    int asked = 0;
};

/// The machine shop over a body and a shelf of `onHand` items, each call timed
/// by a clock that moves `step`, run until it ends: it ends in `state` with
/// `left` items on the shelf.
void runShop(const char *run, bool overreaching, uint16_t onHand, uint64_t step, const std::string &state,
             uint16_t left) {
    using Machine = G::shop::shop;
    const std::unique_ptr<seam_stock_deployment_t, RetireStock> deployment(
        seam_stock_deploy(overreaching, onHand, step));
    if (!deployment) {
        expect(false, run, "no deployment of stock");
        return;
    }
    ShopHost host(deployment.get());
    Machine machine(host);
    expect(machine.initialize() == std::nullopt, run, "the machine did not start");
    // The call `asking` makes as it is entered answers on the external queue;
    // what follows it is one macrostep.
    for (int i = 0; i < 4 && !machine.isInFinalState(); ++i) {
        machine.step();
    }
    expect(machine.isInFinalState(), run, "the machine did not end");
    expect(Machine::PolicyType::getStateName(machine.getCurrentState()) == state, run, "it ended in another state");
    expect(seam_stock_on_hand(deployment.get()) == left, run, "the shelf holds another count");
    expect(host.asked > 0, run, "the host was never asked for the caller");
}

/// The host of the machine desk.
struct DeskHost : G::desk::DeskActions {
    explicit DeskHost(seam_label_deployment_t *made) : deployment(made) {}

    ::label_caller *label() override {
        return seam_label_caller(deployment);
    }

    seam_label_deployment_t *deployment;
};

/// The machine desk over a body that answers as `body` says, each call timed
/// by a clock that moves `step`, run until it ends or stands still: it is in
/// `state` then, having printed `prints` times and filed `files` times, the
/// last under `filedTitle` when it filed.
void runDesk(const char *run, seam_label_body_t body, uint64_t step, const std::string &state, bool over,
             unsigned prints, unsigned files, const std::string &filedTitle) {
    using Machine = G::desk::desk;
    const std::unique_ptr<seam_label_deployment_t, RetireLabel> deployment(seam_label_deploy(body, step));
    if (!deployment) {
        expect(false, run, "no deployment of label");
        return;
    }
    DeskHost host(deployment.get());
    Machine machine(host);
    expect(machine.initialize() == std::nullopt, run, "the machine did not start");
    // Each of the two calls answers on the external queue; what follows the
    // second is one macrostep.
    for (int i = 0; i < 8 && !machine.isInFinalState(); ++i) {
        machine.step();
    }
    expect(machine.isInFinalState() == over, run, "the machine ended, or did not, against the run");
    expect(Machine::PolicyType::getStateName(machine.getCurrentState()) == state, run, "it is in another state");
    expect(seam_label_prints(deployment.get()) == prints, run, "the printer ran another number of times");
    expect(seam_label_files(deployment.get()) == files, run, "the cabinet was filed another number of times");
    if (files == 0) {
        return;
    }
    expect(seam_label_filed_title(deployment.get()) == filedTitle, run, "another title was filed");
    // The code the reader answered, bytes no text holds, filed as the machine
    // held it.
    const uint8_t *code = nullptr;
    const size_t len = seam_label_filed_code(deployment.get(), &code);
    const std::vector<uint8_t> filed(code, code + len);
    const std::vector<uint8_t> read(SEAM_LABEL_READ_CODE, SEAM_LABEL_READ_CODE + SEAM_LABEL_READ_CODE_LEN);
    expect(filed == read, run, "another code was filed");
}

struct RetireMeter {
    void operator()(seam_meter_deployment_t *deployment) const {
        seam_meter_retire(deployment);
    }
};

/// The host of the machine gauge.
struct GaugeHost : G::gauge::GaugeActions {
    explicit GaugeHost(seam_meter_deployment_t *made) : deployment(made) {}

    ::meter_caller *meter() override {
        return seam_meter_caller(deployment);
    }

    seam_meter_deployment_t *deployment;
};

/// The machine gauge over a body that answers as `body` says, run until it ends
/// or stands still: it is in `state` then, having filed `files` times, the last
/// time `filed`, which no seal was when it is empty.
void runGauge(const char *run, seam_meter_body_t body, const std::string &state, bool over, unsigned files,
              const std::optional<std::vector<uint8_t>> &filed) {
    using Machine = G::gauge::gauge;
    const std::unique_ptr<seam_meter_deployment_t, RetireMeter> deployment(seam_meter_deploy(body));
    if (!deployment) {
        expect(false, run, "no deployment of meter");
        return;
    }
    GaugeHost host(deployment.get());
    Machine machine(host);
    expect(machine.initialize() == std::nullopt, run, "the machine did not start");
    // Each of the two calls answers on the external queue; what follows the
    // second is one macrostep.
    for (int i = 0; i < 8 && !machine.isInFinalState(); ++i) {
        machine.step();
    }
    expect(machine.isInFinalState() == over, run, "the machine ended, or did not, against the run");
    expect(Machine::PolicyType::getStateName(machine.getCurrentState()) == state, run, "it is in another state");
    expect(seam_meter_files(deployment.get()) == files, run, "the cabinet was filed another number of times");
    if (files == 0) {
        return;
    }
    const uint8_t *seal = nullptr;
    size_t len = 0;
    std::optional<std::vector<uint8_t>> held;
    if (seam_meter_filed(deployment.get(), &seal, &len)) {
        held = std::vector<uint8_t>(seal, seal + len);
    }
    expect(held == filed, run, "another seal was filed");
}

}  // namespace

int main() {
    runShop("shop over a body that keeps the contract", false, 10, 0, "granted", 10);
    runShop("shop over a shelf that holds less than is wanted", false, 2, 0, "short", 0);
    runShop("shop over a body that answers more than was wanted", true, 10, 0, "broken", 7);
    runShop("shop over a restock that returns late", false, 10, 1000, "late", 10);
    runDesk("desk over a body that keeps the contract", SEAM_LABEL_KEEPS, 0, "filed", true, 1, 1, "ada-2");
    runDesk("desk over a body that answers no title", SEAM_LABEL_UNTITLED, 0, "broken", true, 1, 0, "");
    runDesk("desk over a file that returns late", SEAM_LABEL_KEEPS, 1000, "late", true, 1, 1, "ada-2");
    runDesk("desk over a body that answers an overlong code", SEAM_LABEL_OVERLONG, 0, "scanning", false, 1, 0, "");
    runGauge("gauge over a body that answers a seal", SEAM_METER_SEALS, "whole", true, 1,
             std::vector<uint8_t>(SEAM_METER_SEAL, SEAM_METER_SEAL + SEAM_METER_SEAL_LEN));
    runGauge("gauge over a body that answers no seal", SEAM_METER_ABSENT, "absent", true, 1, std::nullopt);
    runGauge("gauge over a body that answers a seal of no byte", SEAM_METER_EMPTY, "broken", true, 0, std::nullopt);
    runGauge("gauge over a body that answers an overlong seal", SEAM_METER_OVERLONG, "tagging", false, 0, std::nullopt);
    return failures == 0 ? 0 : 1;
}
