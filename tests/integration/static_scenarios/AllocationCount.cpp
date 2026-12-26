// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The count of a machine's allocations, and the global operators it is made by
// (AllocationCount.h says what is counted).

#include "integration/static_scenarios/AllocationCount.h"

#include <cstddef>
#include <cstdlib>
#include <fstream>
#include <new>
#include <utility>

#include <gtest/gtest.h>

namespace SCE::Tests::StaticScenario {

namespace {

thread_local Side working = Side::Host;
thread_local std::size_t machinesAllocations = 0;

#if defined(SCE_COUNT_ALLOCATIONS)
/// One allocation more, where it is the machine's.
void countAllocation() noexcept {
    if (working == Side::Machine) {
        ++machinesAllocations;
    }
}
#endif

}  // namespace

AllocationsOf::AllocationsOf(Side side) noexcept : before_(std::exchange(working, side)) {}

AllocationsOf::~AllocationsOf() {
    working = before_;
}

void reportAllocations(const std::string &scenario, const std::string &step) {
    const std::size_t made = std::exchange(machinesAllocations, 0);
    const char *report = std::getenv("SCE_ALLOCATION_REPORT");
    if (report == nullptr) {
        return;
    }
#if defined(SCE_COUNT_ALLOCATIONS)
    std::ofstream out(report, std::ios::app);
    out << scenario << '\t' << step << '\t' << made << '\n';
    out.flush();
    EXPECT_TRUE(out.good()) << "the allocations of " << scenario << " are not written to " << report;
#else
    static_cast<void>(made);
    ADD_FAILURE() << "SCE_ALLOCATION_REPORT asks for the allocations of " << scenario << ", step " << step
                  << ", of a build that counts none: configure it with -DSCE_COUNT_ALLOCATIONS=ON";
#endif
}

}  // namespace SCE::Tests::StaticScenario

#if defined(SCE_COUNT_ALLOCATIONS)

// The array and the non-throwing forms are the library's, and each calls one of these.

void *operator new(std::size_t size) {
    ::SCE::Tests::StaticScenario::countAllocation();
    if (void *held = std::malloc(size == 0 ? 1 : size)) {
        return held;
    }
    throw std::bad_alloc();
}

void *operator new(std::size_t size, std::align_val_t alignment) {
    ::SCE::Tests::StaticScenario::countAllocation();
    const auto boundary = static_cast<std::size_t>(alignment);
    // `std::aligned_alloc` takes a whole number of its boundaries.
    const std::size_t whole = size == 0 ? boundary : (size + boundary - 1) / boundary * boundary;
    if (void *held = std::aligned_alloc(boundary, whole)) {
        return held;
    }
    throw std::bad_alloc();
}

void operator delete(void *held) noexcept {
    std::free(held);
}

void operator delete(void *held, std::size_t) noexcept {
    std::free(held);
}

void operator delete(void *held, std::align_val_t) noexcept {
    std::free(held);
}

void operator delete(void *held, std::size_t, std::align_val_t) noexcept {
    std::free(held);
}

#endif
