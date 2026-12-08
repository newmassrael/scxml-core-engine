// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A C++ machine is built from the values its deployment supplies (docs/adr/0109, D12;
// docs/SCE_ACCEPTED_SUBSET.md §2.15, "A value the deployment supplies"), run with no script
// engine, as the Rust machine is (backends/rust/tests/tests/a_machine_reads_its_deployments_values.rs).
// The machine is generated from sce-build/tests/fixtures/static_datamodel/static_deployment.scxml
// where the test target is built (tests/CMakeLists.txt).
//
// The machine reads a record and a list, from the configuration its deployment writes under
// it (`deployment/deploy.yaml`, which the build checks and writes as
// `deployment/static_deployment.config.json`, held to that text by
// sce-build/tests/a_machine_reads_the_values_its_deployment_supplies.rs) and from a file a
// host names (`deployment/from_file.json`). A configuration that is no value of the types is
// refused by the reader with the lift's code, pointer and bound, and no machine is built.
//
// A second machine, static_deployed_table.scxml, reads a table: a list of records under a named
// bound, a row at a time by an index, from the configuration `deployment/table.yaml` writes
// under it (`deployment/static_deployed_table.config.json`, held to that text by the same test
// of the build). A table of one row more than the bound (`deployment/too_many_rows.json`) is
// refused by the reader, and no machine is built.

#include <fstream>
#include <optional>
#include <sstream>
#include <string>

#include <gtest/gtest.h>

#include "integration/static_scenarios/StaticScenarioReplay.h"
#include "static_deployed_table_sm.h"
#include "static_deployment_sm.h"

namespace SCE::Tests {
namespace {

namespace P = ::SCE::Generated::static_deployment;
using Machine = P::static_deployment;
using Deployment = P::static_deploymentDeployment;

namespace T = ::SCE::Generated::static_deployed_table;
using TableMachine = T::static_deployed_table;
using Table = T::static_deployed_tableDeployment;

/// The text of `name` under the fixture's `deployment/` directory.
std::string configuration(const std::string &name) {
    std::ifstream in(std::string(SCE_PROJECT_ROOT) + "/sce-build/tests/fixtures/static_datamodel/deployment/" + name);
    EXPECT_TRUE(in.good()) << name << " is read";
    std::stringstream text;
    text << in.rdbuf();
    return text.str();
}

/// The values `text` holds, read as a host reads them at start.
Deployment readValues(const std::string &text) {
    Deployment deployment;
    const ::SCE::Common::EventPayloadRefusal refusal = Deployment::read(text, deployment);
    EXPECT_TRUE(refusal.empty()) << "the configuration reads: " << refusal.reason();
    return deployment;
}

void takeRow(Machine &machine) {
    machine.raiseExternal("row.taken", "");
    StaticScenario::settleRounds(machine);
}

// The values the deployment writes are what the machine starts on: an initial value reads
// each, the entry reads the record's text and the list's first element, and a guard reads
// the count it started from.
TEST(AMachineReadsItsDeploymentsValuesTest, AMachineStartsOnTheValuesItsDeploymentWrites) {
    Machine machine(readValues(configuration("static_deployment.config.json")));
    EXPECT_EQ(machine.initialize(), std::nullopt);
    EXPECT_EQ(machine.remaining(), 2u) << "the record's `max_rows`";
    EXPECT_EQ(machine.host_count(), 2u) << "the list's length";
    EXPECT_EQ(machine.label(), "main") << "the record's `label`";
    EXPECT_EQ(machine.first_host(), "a.example") << "the list's first element";
    EXPECT_EQ(machine.refused(), 0u);
    for (int n = 0; n < 3; ++n) {
        takeRow(machine);
    }
    EXPECT_EQ(machine.remaining(), 0u) << "two rows were taken";
    EXPECT_EQ(machine.refused(), 1u) << "the third found none left";
}

// A file a host reads is read by the same reader: its members in an order of their own,
// and one the machine declares no value of stepped over.
TEST(AMachineReadsItsDeploymentsValuesTest, AMachineStartsOnTheValuesAFileHolds) {
    Machine machine(readValues(configuration("from_file.json")));
    EXPECT_EQ(machine.initialize(), std::nullopt);
    EXPECT_EQ(machine.remaining(), 5u);
    EXPECT_EQ(machine.host_count(), 1u);
    EXPECT_EQ(machine.label(), "file");
    EXPECT_EQ(machine.first_host(), "c.example");
}

// A configuration that does not read refuses the start: the host is told the code, the
// place and the bound, and the values it would have built a machine from are left as they
// were.
TEST(AMachineReadsItsDeploymentsValuesTest, AConfigurationThatDoesNotReadRefusesTheStart) {
    Deployment untouched;
    ::SCE::Common::EventPayloadRefusal refusal = Deployment::read(configuration("too_many_hosts.json"), untouched);
    ASSERT_FALSE(refusal.empty()) << "five hosts are past the four the list holds";
    EXPECT_EQ(refusal.code(), ::SCE::Common::RefusalCode::TooMany);
    EXPECT_EQ(refusal.pointer(), "/hosts");
    EXPECT_EQ(refusal.bound(), std::optional<uint32_t>(4u));
    EXPECT_EQ(untouched.v_hosts.size(), 0u) << "nothing of a refused configuration is kept";

    refusal = Deployment::read(configuration("missing_hosts.json"), untouched);
    ASSERT_FALSE(refusal.empty()) << "a value the machine declares is missing";
    EXPECT_EQ(refusal.code(), ::SCE::Common::RefusalCode::Missing);
    EXPECT_EQ(refusal.pointer(), "/hosts");

    refusal = Deployment::read("", untouched);
    EXPECT_EQ(refusal.code(), ::SCE::Common::RefusalCode::NotJson);
    refusal = Deployment::read("[]", untouched);
    EXPECT_EQ(refusal.code(), ::SCE::Common::RefusalCode::NotObject);
}

/// The table `text` holds, read as a host reads it at start.
Table readTable(const std::string &text) {
    Table table;
    const ::SCE::Common::EventPayloadRefusal refusal = Table::read(text, table);
    EXPECT_TRUE(refusal.empty()) << "the table reads: " << refusal.reason();
    return table;
}

void raise(TableMachine &machine, const std::string &event) {
    machine.raiseExternal(event, "");
    StaticScenario::settleRounds(machine);
}

// The table the deployment writes is read a row at a time by an index: every row's chip,
// register and bits are the ones the configuration wrote at that index, the waits add up to
// the table's, and the row after the last is no row, which reads nothing, moves nothing and
// raises error.execution.
TEST(AMachineReadsItsDeploymentsValuesTest, AMachineReadsTheTableItsDeploymentWritesARowAtATime) {
    const std::string text = configuration("static_deployed_table.config.json");
    const StaticScenario::json rows = StaticScenario::json::parse(text).at("rows");
    ASSERT_EQ(rows.size(), 24u) << "the rows the deployment writes";
    TableMachine machine(readTable(text));
    EXPECT_EQ(machine.initialize(), std::nullopt);
    EXPECT_EQ(machine.row_count(), 24u) << "the list's length";
    uint32_t waited = 0u;
    for (size_t index = 0; index < rows.size(); ++index) {
        raise(machine, "row.next");
        EXPECT_EQ(static_cast<uint32_t>(machine.chip()), rows[index].at("chip").get<uint32_t>()) << "row " << index;
        EXPECT_EQ(static_cast<uint32_t>(machine.reg()), rows[index].at("reg").get<uint32_t>()) << "row " << index;
        EXPECT_EQ(static_cast<uint32_t>(machine.bits()), rows[index].at("bits").get<uint32_t>()) << "row " << index;
        waited += rows[index].at("wait_ms").get<uint32_t>();
        EXPECT_EQ(machine.waited_ms(), waited) << "row " << index;
        EXPECT_EQ(machine.errors(), 0u) << "row " << index << " is a row of the table";
    }
    raise(machine, "row.next");
    EXPECT_EQ(machine.errors(), 1u) << "index 24 is not below the length";
    EXPECT_EQ(machine.cursor(), 24u) << "the cursor stays where it was";
    EXPECT_EQ(machine.written(), 24u) << "and nothing more is written";

    raise(machine, "rows.total");
    EXPECT_EQ(machine.total_wait_ms(), waited) << "the walk reads every row";
    EXPECT_EQ(machine.errors(), 1u) << "and fails nothing";
}

// A table past its bound refuses the start: the host is told the code, the place and the
// bound, 32 as the document writes the limit `i2c_rows`, and the table it would have built a
// machine from is left as it was. A row that is no value of its record is named by its index.
TEST(AMachineReadsItsDeploymentsValuesTest, ATablePastItsBoundRefusesTheStart) {
    Table untouched;
    ::SCE::Common::EventPayloadRefusal refusal = Table::read(configuration("too_many_rows.json"), untouched);
    ASSERT_FALSE(refusal.empty()) << "33 rows are past the 32 the table holds";
    EXPECT_EQ(refusal.code(), ::SCE::Common::RefusalCode::TooMany);
    EXPECT_EQ(refusal.pointer(), "/rows");
    EXPECT_EQ(refusal.bound(), std::optional<uint32_t>(32u));
    EXPECT_EQ(untouched.v_rows.size(), 0u) << "nothing of a refused table is kept";

    refusal = Table::read(
        R"({"rows":[{"chip":1,"reg":2,"bits":3,"wait_ms":4},{"chip":1,"reg":65536,"bits":3,"wait_ms":4}]})", untouched);
    ASSERT_FALSE(refusal.empty()) << "a register past sixteen bits";
    EXPECT_EQ(refusal.code(), ::SCE::Common::RefusalCode::OutOfRange);
    EXPECT_EQ(refusal.pointer(), "/rows/1/reg");
    EXPECT_EQ(untouched.v_rows.size(), 0u) << "the row before it, which read, is not kept either";
}

}  // namespace
}  // namespace SCE::Tests
