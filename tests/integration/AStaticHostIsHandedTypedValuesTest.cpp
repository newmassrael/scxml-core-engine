// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// datamodel="sce-static" (docs/SCE_ACCEPTED_SUBSET.md §2.15) under generated C++: what a
// host is handed. A host action takes the machine's variables as typed arguments, each
// read when the call is made, and an argument that cannot be computed stops the call; a
// published byte string, record or list is lent where the machine holds it, not copied.

#include <cstdint>
#include <functional>
#include <optional>
#include <string>
#include <type_traits>
#include <utility>
#include <vector>

#include <gtest/gtest.h>

#include "static_bytes_sm.h"
#include "static_host_call_arguments_sm.h"
#include "static_host_call_sm.h"
#include "static_record_bytes_sm.h"

namespace SCE::Tests {
namespace {

namespace G = ::SCE::Generated;

/// What a host recorded of the calls a machine made, as `(name, value…)` text.
using Calls = std::vector<std::string>;

/// Whether what stands at `place` stands in `machine`, and in no allocation of its own.
template <typename Machine> bool lies_in(const Machine &machine, const void *place) {
    const std::less<const void *> before;
    return !before(place, &machine) && before(place, &machine + 1);
}

// A host action takes the machine's variables as typed arguments, each read when the call
// is made: one call per entry of `idle`, with the datamodel as it stood.
TEST(AStaticHostIsHandedTypedValuesTest, AHostActionTakesTypedDatamodelArguments) {
    namespace Hc = G::static_host_call;

    struct Host : Hc::StaticHostCallActions {
        Calls calls;

        void showAttempts(uint32_t count, bool exhausted) override {
            calls.push_back(std::to_string(count) + (exhausted ? ",true" : ",false"));
        }

        void showDue(std::optional<int32_t>, std::optional<bool>) override {}
    } host;

    Hc::static_host_call machine(host);
    EXPECT_EQ(machine.initialize(), std::nullopt);
    for (int i = 0; i < 4; ++i) {
        machine.raiseExternal("retry");
        machine.step();
    }
    // The fourth retry finds `attempts < 3` false and re-enters nothing.
    EXPECT_EQ(host.calls, (Calls{"0,false", "1,false", "2,false", "3,true"}));
}

// A host action takes an argument that may be absent as a `std::optional` (docs/adr/0055,
// step 10): `showDue(day, urgent)` takes `due`, an `optional<int32>`, and `urgent`, an
// `optional<bool>`. `plan` gives `due` a day and leaves `urgent` absent, `escalate` gives
// `urgent` a value, and `unplan` makes `due` absent and `urgent` false, which is a value and
// not an absent flag.
TEST(AStaticHostIsHandedTypedValuesTest, AHostActionTakesAnArgumentThatMayBeAbsentAsAnOptional) {
    namespace Hc = G::static_host_call;

    struct Host : Hc::StaticHostCallActions {
        Calls calls;

        void showAttempts(uint32_t, bool) override {}

        void showDue(std::optional<int32_t> day, std::optional<bool> urgent) override {
            const std::string dayText = day.has_value() ? std::to_string(*day) : std::string("none");
            const std::string urgentText = urgent.has_value() ? (*urgent ? "true" : "false") : "none";
            calls.push_back(dayText + "," + urgentText);
        }
    } host;

    Hc::static_host_call machine(host);
    EXPECT_EQ(machine.initialize(), std::nullopt);
    for (const char *event : {"plan", "escalate", "unplan"}) {
        machine.raiseExternal(event);
        machine.step();
    }
    EXPECT_EQ(host.calls, (Calls{"7,none", "7,true", "none,false"}));
}

// An argument that cannot be computed is a failure, not a wrapped value: the host is not
// called, `error.execution` is raised in the call's place, and the block the call stands in
// ends (docs/adr/0167, D4), so the element after it does not run.
TEST(AStaticHostIsHandedTypedValuesTest, AnArgumentThatOverflowsStopsTheCallAndRaisesAnError) {
    namespace Hc = G::static_host_call_arguments;

    struct Host : Hc::StaticHostCallArgumentsActions {
        Calls calls;

        void report(uint8_t next) override {
            calls.push_back(std::to_string(next));
        }
    } host;

    Hc::static_host_call_arguments machine(host);
    EXPECT_EQ(machine.initialize(), std::nullopt);

    machine.raiseExternal("fine");
    machine.step();
    EXPECT_EQ(host.calls, (Calls{"251"})) << "250 + 1 fits a uint8";
    EXPECT_EQ(machine.errors(), 0);
    EXPECT_EQ(machine.followed(), 1) << "the element after a call that was made runs";

    machine.raiseExternal("overflow");
    machine.step();
    EXPECT_EQ(host.calls, (Calls{"251"})) << "250 + 10 does not fit, so the host is not called with 4";
    EXPECT_EQ(machine.errors(), 1) << "error.execution was raised and the machine saw it";
    EXPECT_EQ(machine.followed(), 1) << "the refused call ends its block, so the element after it does not run";
}

// A host is handed a byte string as a view of the one the machine holds in place
// (docs/adr/0086, section 16.12): its elements lie in the machine itself, so nothing is
// allocated and nothing copied, and a view writes into nothing. A view keeps the length
// it was lent with, so a host that asks again reads the value the variable holds then.
// Asserted when the test runs, so a reader that copies, or a machine that allocates its
// byte string, is a test that fails and not a tree that stops compiling. `fill` assigns
// `abcdefgh` to `frame`, which starts at `ab`.
TEST(AStaticHostIsHandedTypedValuesTest, APublishedByteStringIsLentWhereTheMachineHoldsIt) {
    namespace Sb = G::static_bytes;
    using Lent = decltype(std::declval<const Sb::static_bytes &>().frame());
    EXPECT_TRUE((std::is_same_v<Lent, SCE::Forge::Bytes<8>>)) << "a published byte string is lent as a view of it";

    Sb::static_bytes machine;
    EXPECT_EQ(machine.initialize(), std::nullopt);
    const SCE::Forge::Bytes<8> lent = machine.frame();
    EXPECT_EQ(std::string(lent.begin(), lent.end()), "ab");
    const void *const at = lent.data();
    EXPECT_TRUE(lies_in(machine, at)) << "what is lent lies in the machine";

    machine.raiseExternal("fill");
    machine.step();
    EXPECT_EQ(std::string(machine.frame().begin(), machine.frame().end()), "abcdefgh");
    EXPECT_TRUE(machine.frame().data() == at) << "the variable is written where it stands";
    EXPECT_EQ(lent.size(), 2u) << "and what was lent before keeps the length it was lent with";
}

// A record is lent by `const` reference and a list of them as a view of its bound, each
// where the machine holds it. `keep` appends the record `last` holds to `frames`.
TEST(AStaticHostIsHandedTypedValuesTest, APublishedRecordAndAListOfThemAreLentWhereTheMachineHoldsThem) {
    namespace Rb = G::static_record_bytes;
    using Record = Rb::StaticRecordBytesFramedRecord;
    using Lent = decltype(std::declval<const Rb::static_record_bytes &>().last());
    using Listed = decltype(std::declval<const Rb::static_record_bytes &>().frames());
    EXPECT_TRUE((std::is_same_v<Lent, const Record &>)) << "a published record is lent where it stands";
    EXPECT_TRUE((std::is_same_v<Listed, SCE::Forge::List<Record, 3>>)) << "and a list as a view of it";

    Rb::static_record_bytes machine;
    EXPECT_EQ(machine.initialize(), std::nullopt);
    EXPECT_TRUE(lies_in(machine, machine.last().frame.data())) << "a record's bytes lie in the machine";
    const void *const at = machine.frames().data();
    EXPECT_TRUE(lies_in(machine, at)) << "and so do the elements of a list";
    machine.raiseExternal("keep");
    machine.step();
    ASSERT_EQ(machine.frames().size(), 1u);
    EXPECT_EQ(machine.frames()[0].frame.size(), 2u);
    EXPECT_TRUE(machine.frames().data() == at) << "a list grows where it stands";
}

}  // namespace
}  // namespace SCE::Tests
