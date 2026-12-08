// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

import Testing

@testable import SceRuntime

@Test func aManualClockMovesOnlyWhenTheHostMovesIt() {
    let clock = ManualClock(startUs: 40)
    #expect(clock.elapsedUs() == 40)
    #expect(clock.elapsedUs() == 40)
    clock.advanceUs(0)
    #expect(clock.elapsedUs() == 40)
    clock.advanceUs(25)
    #expect(clock.elapsedUs() == 65)
}

@Test func oneManualClockIsReadByEveryEngineThatSharesIt() {
    let shared = ManualClock()
    let parent: any SceClock = shared
    let child: any SceClock = shared
    shared.advanceUs(7)
    #expect(parent.elapsedUs() == 7)
    #expect(child.elapsedUs() == 7)
}

@Test func aMonotonicClockNeverReadsBackwards() {
    let clock = MonotonicClock()
    var last = clock.elapsedUs()
    #expect(last >= 0)
    for _ in 0..<1000 {
        let now = clock.elapsedUs()
        #expect(now >= last)
        last = now
    }
}
