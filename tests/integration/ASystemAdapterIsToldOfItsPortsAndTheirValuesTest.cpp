// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// What makes the system adapter of a generated test case is told of the system
// ports the test case maps (docs/SCE_TEST_PROFILE.md §11.3, §11.6, §12.4;
// docs/adr/0247, D6 and D12): the component port behind each, the message types of
// its two lists, and what its map hands over, values of the suite's module
// parameters and values the configuration fixes. The two system ports of
// `link_suite` (sce-build/tests/fixtures/ttcn3_export/) are of one type and get
// each value from the other place. The suite and its configuration are the tables
// sce-codegen writes from the documents (tests/CMakeLists.txt); only the system
// adapter, which plays the system under test, is written here. The twin of the
// Rust backends/rust/tests/tests/a_system_adapter_is_told_of_its_ports_and_their_values.rs.

#include <gtest/gtest.h>

#include <cstddef>
#include <cstdint>
#include <memory>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "link_configuration.h"
#include "link_suite.h"
#include "saved/SavedValues.h"
#include "test/Canonical.h"
#include "test/Failure.h"
#include "test/ModuleParameters.h"
#include "test/Refusal.h"
#include "test/Suite.h"
#include "test/SystemAdapter.h"

namespace {

using SCE::Test::Clock;
using SCE::Test::Crossing;
using SCE::Test::Duration;
using SCE::Test::Instant;
using SCE::Test::SystemAdapter;
using SCE::Test::TestBed;
using SCE::Test::TestBedPort;
using SCE::Test::Verdict;

namespace Link = SCE::Generated::LinkConfiguration;

/// How long the device takes to say that its link is up.
constexpr Duration REPORT_DELAY = 500;

/// The device behind one system port: it says once that its link is up.
class Device : public SystemAdapter {
public:
    explicit Device(std::string port) : port_(std::move(port)) {}

    Clock start() override {
        return Clock::virtualTime();
    }

    void send(const std::string &systemPort, const Crossing &, Instant) override {
        ADD_FAILURE() << "no port of the type sends, and '" << systemPort << "' did";
    }

    std::optional<Instant> nextInput(std::optional<Instant>) override {
        return said_ ? std::nullopt : std::optional<Instant>(REPORT_DELAY);
    }

    std::vector<std::pair<std::string, Crossing>> takeInputsDue(Instant now) override {
        std::vector<std::pair<std::string, Crossing>> due;
        if (!said_ && now >= REPORT_DELAY) {
            said_ = true;
            Link::LinkReportValue report{};
            report.up = true;
            due.emplace_back(port_, Link::messageLinkReport(report));
        }
        return due;
    }

    void close() override {}

private:
    std::string port_;
    bool said_ = false;
};

/// What the adapter of a port of the type `link_port` reads of the values its map
/// hands over, each as the type the port type declares.
struct LinkValues {
    std::string address;
    std::vector<std::uint8_t> key;
    std::string openedBy;
    std::uint8_t attempts;

    static LinkValues of(const TestBedPort &port) {
        const SCE::Test::ModuleParameters &values = port.values;
        return LinkValues{SCE::Saved::savedReadString(values.of("link_address"), "link_address"),
                          SCE::Saved::savedReadBytes(values.of("link_key"), "link_key", 4),
                          SCE::Saved::savedReadString(values.of("opened_by"), "opened_by"),
                          SCE::Saved::savedReadUint8(values.of("attempts"), "attempts")};
    }
};

/// Values for the two module parameters of the suite that have no default.
SCE::Test::GivenValues givenFor(const std::string &address) {
    SCE::Test::GivenValues given;
    given.give("device_address", SCE::Test::Canonical::text(address));
    given.give("access_key", SCE::Test::Canonical::bytes(std::vector<std::uint8_t>{0xde, 0xad, 0x00, 0xff}));
    return given;
}

/// docs/adr/0247, D12: two system ports of one type are mapped with a value of each
/// parameter the type declares, one from a module parameter where the other has it
/// from the document, and each port has its own. A value of a module parameter is
/// the one given, or its default. The adapter reads them by the names the type
/// declares, and a value of either origin alike.
TEST(ASystemAdapter, IsToldTheValuesTheMapOfEachOfItsPortsHandsOver) {
    SCE::Test::GivenValues given = givenFor("bench-3");
    given.give("second_attempts", SCE::Test::Canonical::integer(std::uint8_t{5}));
    std::vector<TestBed> beds;
    const auto results = SCE::Test::runSuite(
        SCE::Generated::LinkSuite::suite(), {},
        [&beds](const TestBed &bed) -> std::unique_ptr<SystemAdapter> {
            beds.push_back(bed);
            return std::make_unique<Device>("second");
        },
        given);
    ASSERT_EQ(results.size(), 1u);
    EXPECT_EQ(results[0].testCase, "link_case");
    EXPECT_EQ(results[0].verdict(), Verdict::Pass);
    ASSERT_EQ(beds.size(), 1u) << "one test case has one test bed";
    ASSERT_EQ(beds[0].ports.size(), 2u);
    for (const TestBedPort &port : beds[0].ports) {
        ASSERT_EQ(port.inputs.size(), 1u);
        EXPECT_EQ(port.inputs[0].typeName, "link_report");
        EXPECT_FALSE(port.inputs[0].asOctets);
        EXPECT_TRUE(port.outputs.empty());
        EXPECT_EQ(port.values.values().size(), 4u);
    }
    const TestBedPort &first = beds[0].ports[0];
    EXPECT_EQ(first.systemPort, "first");
    EXPECT_TRUE(first.componentPort == (SCE::Test::Endpoint{"mtc", "sut"}));
    const LinkValues ofFirst = LinkValues::of(first);
    EXPECT_EQ(ofFirst.address, "bench-3");
    EXPECT_EQ(ofFirst.key, (std::vector<std::uint8_t>{0xde, 0xad, 0x00, 0xff}));
    EXPECT_EQ(ofFirst.openedBy, "tester");
    EXPECT_EQ(ofFirst.attempts, 3);
    const TestBedPort &second = beds[0].ports[1];
    EXPECT_EQ(second.systemPort, "second");
    EXPECT_TRUE(second.componentPort == (SCE::Test::Endpoint{"listener", "own"}));
    const LinkValues ofSecond = LinkValues::of(second);
    EXPECT_EQ(ofSecond.address, "the \"second\" link");
    EXPECT_EQ(ofSecond.key, (std::vector<std::uint8_t>{0x0a, 0x0b, 0x0c, 0x0d}));
    EXPECT_EQ(ofSecond.openedBy, "device");
    EXPECT_EQ(ofSecond.attempts, 5);
}

/// docs/adr/0247, D6: what makes the adapter reads the address of the device from
/// the test bed, and where nothing is there it says so, and the test case has no
/// verdict.
TEST(ASystemAdapter, ThatFindsNoDeviceAtItsAddressGivesNoVerdict) {
    const auto results = SCE::Test::runSuite(
        SCE::Generated::LinkSuite::suite(), {},
        [](const TestBed &bed) -> std::unique_ptr<SystemAdapter> {
            const TestBedPort &port = bed.ports.at(0);
            throw SCE::Test::TestSystemFailure(SCE::Test::AdapterFailure::TestLinkUnavailable,
                                               "no device is at " + LinkValues::of(port).address)
                .on(port.systemPort);
        },
        givenFor("bench-4"));
    ASSERT_EQ(results.size(), 1u);
    EXPECT_FALSE(results[0].verdict().has_value());
    ASSERT_NE(results[0].end.failed(), nullptr);
    EXPECT_EQ(results[0].end.failed()->failure.text(),
              "test-link-unavailable: system port 'first': no device is at bench-4");
}

/// §12.4, docs/adr/0247, D4: a module parameter only a map reads has to have a value
/// before any test case runs, as one a component reads has; the others of the suite
/// have a default.
TEST(ASystemAdapter, OfATestBedNobodyNamedIsNotMade) {
    std::vector<std::string> refused;
    try {
        SCE::Test::runSuite(SCE::Generated::LinkSuite::suite(), {},
                            [](const TestBed &) -> std::unique_ptr<SystemAdapter> {
                                ADD_FAILURE() << "an adapter is made";
                                return nullptr;
                            });
    } catch (const SCE::Test::Refusals &refusals) {
        for (const SCE::Test::Refusal &refusal : refusals.all()) {
            EXPECT_TRUE(refusal.misfit == SCE::Test::Misfit(SCE::Test::ValueMisfit::Missing)) << refusal.text();
            refused.push_back(refusal.name);
        }
    }
    EXPECT_EQ(refused, (std::vector<std::string>{"device_address", "access_key"}));
}

}  // namespace
